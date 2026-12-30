use super::*;
#[path = "trigger_events.rs"]
mod events;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
fn advance(g: &mut Game, p: PlayerId, a: Action) {
    g.submit(p, a).unwrap();
}

fn pass_priority(g: &mut Game) {
    let Decision::Priority { player } = g.pending() else { panic!("expected priority") };
    advance(g, player, Action::Pass);
}

fn private_followup(g: &Game, source: ObjectId) -> Value {
    let sel = Selection::default();
    let ids = practice::Printings::default();
    let menu = practice::menu(g, &sel, false).unwrap();
    assert_eq!(practice::entry_followup::source(g), Some(source));
    for other in g.players.iter().skip(1) {
        assert!(followup_request(g, source, &ids, &sel, &menu, other.id).is_err());
    }
    followup_request(g, source, &ids, &sel, &menu, A).unwrap()
}

#[test]
fn copied_entry_preserves_graveyard_choice_and_private_hand_search() {
    let mut db = practice::catalog_db(&[]);
    for title in ["Superior Spider-Man", "Salt Vampire"] {
        let spec = serde_json::from_value(json!({"name":"copied entry","players":[
            {"hand":["Three Steps Ahead"],"battlefield":[title,"Island","Island","Island","Island"]},
            {"hand":["Forest","Shock"],"graveyard":["Storm Crow","Forest"],"library":["Mountain"]},
            {"hand":["Lightning Bolt"]}, {"hand":["Swamp"]}],
            "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &spec).unwrap();
        let original = *g.battlefield.iter().find(|&&id| g.obj(id).card.name == title).unwrap();
        let mut cast = Action::cast(g.player(A).hand[0], vec![Target::Object(original)]);
        if let Action::Cast { choices, .. } = &mut cast { choices.modes = vec![1]; }
        advance(&mut g, A, cast);
        for _ in 0..12 {
            match g.pending() {
                Decision::Priority { .. } => pass_priority(&mut g),
                Decision::PickTargets { .. } => advance(&mut g, A, Action::PickTargets {
                    targets: vec![Target::Player(B)]
                }),
                _ => break,
            }
        }
        let Decision::PickCards { source: Some(src), options, .. } = g.pending() else {
            panic!("no copied entry choice: {:?}", g.pending())
        };
        assert_ne!(src, original);
        assert!(g.obj(src).token);
        let (zone, name) = if title == "Salt Vampire" { ("Hand", "Shock") }
                           else { ("Graveyard", "Storm Crow") };
        assert_eq!(options.len(), 1);
        assert_eq!(g.obj(options[0]).card.name, name);
        let req = private_followup(&g, src);
        assert_ne!(req["selectionPurpose"], "librarySearch");
        let cards: Vec<_> = req["options"].as_array().unwrap().iter()
            .filter_map(|o| o.get("card")).collect();
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0]["id"], options[0].0 + 1);
        assert_eq!(cards[0]["zone"], zone);
        advance(&mut g, A, Action::PickCards { cards: options });
        if title == "Salt Vampire" {
            assert!(g.player(B).exile.iter().any(|&id| g.obj(id).card.name == "Shock"));
            assert!(g.player(B).hand.iter().any(|&id| g.obj(id).card.name == "Mountain"));
        }
    }
}

#[test]
fn bounced_queen_recruits_from_the_old_battlefield_object() {
    let mut db = practice::catalog_db(&[]);
    let spec = serde_json::from_value(json!({"name":"bounced recruit","players":[
        {"battlefield":["The Queen of Dale"],"library":["Forest"]},
        {"hand":["Consider","Unsummon"],"battlefield":["Island","Island"],"library":["Mountain"]}],
        "start":{"turn":4,"active":1,"phase":"main1"}})).unwrap();
    let mut g = mtg_engine::scenario::build(&mut db, &spec).unwrap();
    let first = g.player(B).hand[0];
    let bounce = g.player(B).hand[1];
    advance(&mut g, B, Action::cast(first, vec![]));
    let old = g.stack.last().unwrap().source;
    assert_eq!(g.obj(old).card.name, "The Queen of Dale");
    advance(&mut g, B, Action::cast(bounce, vec![Target::Object(old)]));
    for _ in 0..4 { pass_priority(&mut g); }
    let returned = g.obj(old).moved_to.unwrap();
    let req = private_followup(&g, old);
    assert_eq!(req["sourceCardId"], old.0 + 1);
    assert_eq!(req["sourceCard"]["zone"], "Battlefield");
    assert_eq!(req["minCount"], 1);
    assert!(req["options"].as_array().unwrap().iter().any(|o|
        o["card"]["id"] == returned.0 + 1 && o["card"]["zone"] == "Hand"));
    advance(&mut g, A, Action::PickCards { cards: vec![returned] });
    assert_eq!(g.player(A).hand.len(), 1);
    assert_eq!(g.obj(g.player(A).hand[0]).card.name, "Forest");
    assert!(g.battlefield.iter().any(|&id| g.obj(id).token && g.obj(id).controller == A));
    assert_eq!(g.stack.len(), 1);
}

#[test]
fn bounced_entry_keeps_its_old_source_for_discard_and_search() {
    let mut db = practice::catalog_db(&[]);
    let spec = serde_json::from_value(json!({"name":"bounced entry","players":[
        {"hand":["Formidable Speaker","Mountain"],"battlefield":["Forest","Forest","Forest"],"library":["Storm Crow"]},
        {"hand":["Unsummon"],"battlefield":["Island"]}],
        "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
    let mut g = mtg_engine::scenario::build(&mut db, &spec).unwrap();
    let spell = g.player(A).hand[0];
    advance(&mut g, A, Action::cast(spell, vec![]));
    for _ in 0..3 { pass_priority(&mut g); }
    let old = g.stack.last().unwrap().source;
    let bounce = g.player(B).hand[0];
    advance(&mut g, B, Action::cast(bounce, vec![Target::Object(old)]));
    for _ in 0..4 { pass_priority(&mut g); }
    let new = g.obj(old).moved_to.unwrap();
    assert!(g.player(A).hand.contains(&new));
    if matches!(g.pending(), Decision::PickOptions { .. }) {
        assert_eq!(private_followup(&g, old)["sourceCardId"], old.0 + 1);
        advance(&mut g, A, Action::yes(true));
    }
    for (zone, name) in [("Hand", "Mountain"), ("Library", "Storm Crow")] {
        let req = private_followup(&g, old);
        assert_eq!(req["sourceCardId"], old.0 + 1);
        assert_eq!(req["sourceCard"]["zone"], "Battlefield");
        let Decision::PickCards { options, .. } = g.pending() else { panic!("missing {zone} choice") };
        let id = *options.iter().find(|&&i| g.obj(i).card.name == name).unwrap();
        assert!(req["options"].as_array().unwrap().iter().any(|o|
            o["card"]["id"] == id.0 + 1 && o["card"]["zone"] == zone));
        advance(&mut g, A, Action::PickCards { cards: vec![id] });
    }
    assert!(g.player(A).hand.iter().any(|&i| g.obj(i).card.name == "Storm Crow"));
}

pub fn setup(g: &mut Game, row: &Value) {
    let seq = row["seq"].as_u64().unwrap();
    match row["setup"].as_str() {
        Some("revolt") => events::shock(g, "Storm Crow"),
        Some("tapped") => {
            let id = *g
                .battlefield
                .iter()
                .find(|&&i| g.obj(i).card.name == "Runeclaw Bear")
                .unwrap();
            std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
        }
        Some(which @ ("spell" | "death")) => {
            let targets = if which == "death" {
                let name = if seq == 213 {
                    "Storm Crow"
                } else {
                    "Runeclaw Bear"
                };
                let id = *g
                    .battlefield
                    .iter()
                    .find(|&&i| g.obj(i).card.name == name)
                    .unwrap();
                vec![Target::Object(id)]
            } else {
                vec![]
            };
            advance(g, B, Action::cast(g.player(B).hand[0], targets));
            advance(g, B, Action::Pass);
            if which == "death" {
                advance(g, A, Action::Pass);
                advance(g, B, Action::Pass);
            }
        }
        Some("attack") => {
            let p = g.active;
            let them = if p == A { B } else { A };
            let id = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).card.name == "Swab Goblin")
                .unwrap();
            for _ in 0..12 {
                if matches!(g.pending(), Decision::DeclareAttackers { .. }) {
                    break;
                }
                advance(g, g.pending().player().unwrap(), Action::Pass);
            }
            advance(
                g,
                p,
                Action::DeclareAttackers {
                    attackers: vec![(id, Target::Player(them))],
                },
            );
            if p == B {
                advance(g, B, Action::Pass);
            }
        }
        None => (),
        _ => panic!("unknown fixture"),
    }
    assert_eq!(g.pending().player(), Some(A), "priority setup");
}

// Focused postconditions for the frozen entry fixtures. Branch probes only mutate clones.
pub fn verify(g: &Game, row: &Value, stack_after_trigger: Option<usize>) {
    let seq = row["seq"].as_u64().unwrap();
    let name = |id| g.obj(id).card.name.as_str();
    let find = |title: &str| *g.battlefield.iter().find(|&&i| name(i) == title).unwrap();
    match seq {
        4 | 89 | 107 => {
            let source = find(row["name"].as_str().unwrap());
            let mut next = g.clone();
            for _ in 0..48 {
                if next.active == B {
                    break;
                }
                let p = next.pending().player().unwrap();
                let action = match next.pending() {
                    Decision::Priority { .. } => Action::Pass,
                    Decision::DeclareAttackers { .. } => {
                        Action::DeclareAttackers { attackers: vec![] }
                    }
                    _ => practice::bot(&next, p),
                };
                advance(&mut next, p, action);
            }
            assert_eq!(next.active, B);
            if seq == 107 {
                for (title, pt) in [("Storm Crow", (1, 2)), ("Runeclaw Bear", (2, 2))] {
                    let id = find(title);
                    assert!(next.battlefield.contains(&id));
                    let view = next.card_view(id);
                    assert_eq!((view.power, view.toughness), (Some(pt.0), Some(pt.1)));
                }
            }
            let v = next.card_view(source);
            assert_eq!(
                (v.power, v.toughness),
                (Some(3), Some(if seq == 4 { 2 } else { 3 }))
            );
        }
        294 | 325 => {
            let (target, counter) = if seq == 294 {
                ("Runeclaw Bear", "SHIELD")
            } else {
                ("Storm Crow", "INDESTRUCTIBLE")
            };
            let counters = &g.obj(find(target)).counters;
            assert_eq!(
                counters.get(&mtg_engine::card::CounterKind::Named(counter.into())),
                Some(&1),
                "{target}: {counters:?}"
            );
        }
        9 => assert!(
            g.player(B).exile.iter().any(|&id| name(id) == "Holy Day"),
            "not exiled"
        ),
        28 => assert!(
            g.player(B)
                .library
                .iter()
                .any(|&id| name(id) == "Storm Crow"),
            "not shuffled in"
        ),
        44 => {
            let tower = find("Command Tower");
            let mut copy = g.clone();
            for _ in 0..36 {
                if copy.stack.iter().any(|t| t.source == tower) {
                    return;
                }
                let p = copy.pending().player().unwrap();
                let action = match copy.pending() {
                    Decision::Priority { .. } => Action::Pass,
                    Decision::DeclareAttackers { .. } => {
                        Action::DeclareAttackers { attackers: vec![] }
                    }
                    _ => practice::bot(&copy, p),
                };
                copy.submit(p, action).unwrap();
            }
            panic!("no upkeep trigger");
        }
        109 | 333 | 350 => assert_eq!(stack_after_trigger, Some(0), "spell survived counter"),
        131 => assert_eq!(stack_after_trigger, Some(2), "no spell copy"),
        339 => {
            let id = *g
                .player(A)
                .graveyard
                .iter()
                .find(|&&i| name(i) == "Shock")
                .unwrap();
            let mut copy = g.clone();
            let land = find("Mountain");
            std::sync::Arc::make_mut(&mut copy.objects[land.0 as usize]).tapped = false;
            let mut action = Action::cast(id, vec![Target::Player(B)]);
            if let Action::Cast { choices, .. } = &mut action {
                choices.flashback = true;
            }
            copy.submit(A, action).expect("flashback rejected");
        }
        363 => {
            let id = *g
                .battlefield
                .iter()
                .find(|&&id| name(id) == "Bone Saw" && g.obj(id).controller == A)
                .unwrap();
            assert!(
                g.legal_actions_of_card(A, id)
                    .iter()
                    .any(|a| matches!(a, Action::Activate { .. })),
                "missing ability"
            );
        }
        456 => {
            let goblin = find("Swab Goblin");
            assert!(!g
                .combat
                .as_ref()
                .unwrap()
                .attackers
                .iter()
                .any(|&(id, _)| id == goblin));
        }
        463 => {
            let id = *g
                .battlefield
                .iter()
                .find(|&&id| name(id) == "Bone Saw" && g.obj(id).controller == A)
                .unwrap();
            assert!(
                g.obj(id).attached_to.is_none(),
                "optional target was declined"
            );
        }
        _ => {}
    }
}

fn menu_action(
    frames: &mut Vec<Value>,
    replies: &[Value],
    row: &Value,
    g: &Game,
    ids: &practice::Printings,
    mem: &LibraryMemory,
    commands: &mut std::collections::VecDeque<&str>,
    who: PlayerId,
) -> Action {
    let mut sel = Selection::default();
    for _ in 0..80 {
        let m = practice::menu(g, &sel, false).unwrap();
        let key = commands.pop_front().expect("missing UI action");
        let pos = m
            .choices
            .iter()
            .position(|c| c.key == key)
            .unwrap_or_else(|| {
                panic!(
                    "unknown {key} {:?}",
                    m.choices.iter().map(|o| &o.key).collect::<Vec<_>>()
                )
            });
        let mut v = views(g, ids, mem, "Constructed", who.0 + 1, true, &sel).remove(who.0 as usize);
        let (op, mut req) = if let Some(id) = practice::entry_followup::source(g) {
            (
                "followup",
                followup_request(g, id, ids, &sel, &m, who).unwrap(),
            )
        } else if let Some(id) = practice::entry_choice::source(g) {
            (
                if m.kind == "dialog" { "mode" } else { "target" },
                entry_request(g, id, &sel, &m, &v, (who.0 + 1) as usize).unwrap(),
            )
        } else {
            assert_eq!(m.kind, "InputPassPriority");
            let options: Vec<_> = m
                .choices
                .iter()
                .map(|c| json!({"id":c.key,"label":c.label}))
                .collect();
            (
                "cast",
                json!({"seat":1,"playerSeat":1,"kind":m.kind,"message":m.message,"options":options}),
            )
        };
        assert_eq!(req["options"][pos]["id"], key);
        let seq = frames.len() + 1;
        req["requestId"] = json!(seq);
        v["request"] = req;
        v["awaitingInput"] = json!(true);
        let frame = json!({"seq":seq,"name":row["name"],"result":{"view":v,"index":pos,"key":row["key"],"option":key,"operation":op}});
        let pos = if let Some(reply) = replies.get(seq - 1) {
            assert_eq!(reply["seq"], seq);
            assert_eq!(reply["name"], row["name"]);
            assert_eq!(reply["key"], row["key"]);
            assert_eq!(reply["calls"], 1);
            assert_eq!(reply["error"], "");
            assert_eq!(reply["index"], pos);
            reply["index"].as_u64().unwrap() as usize
        } else {
            pos
        };
        frames.push(frame);
        match m.choices[pos].answer.clone() {
            Answer::Submit(a) => return a,
            Answer::Toggle(i) => sel.cards.push(i),
            Answer::PickNewTarget(t) => sel.new_targets.push(t),
            Answer::Arrange(i, j) => {
                sel.piles[j].push(i);
                if let Decision::Arrange { cards, purpose, .. } = g.pending() {
                    if cards.len() == 1 {
                        return crate::arrange::answer(purpose, sel.piles);
                    }
                }
            }
            _ => panic!("unhandled input"),
        }
    }
    panic!("menu did not terminate")
}
fn resolve(frames: &mut Vec<Value>, replies: &[Value], mut g: Game, row: &Value, ai: bool) {
    let mut commands: std::collections::VecDeque<_> = row["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let mut mem = LibraryMemory::default();
    let mut ids = practice::Printings::default();
    let name = row["name"].as_str().unwrap();
    match row["seq"].as_u64().unwrap() {
        41 => commands.push_back("confirm-cards"),
        124 => commands.extend(["choice:0", "card:26"]),
        308 | 370 => commands.push_back("choice:0"),
        _ => (),
    }
    let source = g.player(A).hand[0];
    ids.set_fixture(source, row["key"].as_str().unwrap());
    let cast = if ai {
        practice::bot(&g, A)
    } else {
        menu_action(frames, replies, row, &g, &ids, &mem, &mut commands, A)
    };
    assert!(matches!(cast, Action::Cast{card,..} if card==source));
    let mut poor = g.clone();
    for id in poor.battlefield.clone() {
        if poor.obj(id).controller == A {
            std::sync::Arc::make_mut(&mut poor.objects[id.0 as usize]).tapped = true;
        }
    }
    assert!(poor.submit(A, cast.clone()).is_err());
    let old = g.stack.len();
    mem.submit(&mut g, &mut ids, A, cast).unwrap();
    assert_eq!(g.stack.len(), old + 1);
    for _ in 0..2 {
        let p = g.pending().player().unwrap();
        mem.submit(&mut g, &mut ids, p, Action::Pass).unwrap();
    }
    let entered = *g
        .battlefield
        .iter()
        .find(|&&i| g.obj(i).card.name == name)
        .expect("not on battlefield");
    if row["event"]=="dies" || row["event"]=="attack" {
        assert!(g.stack.is_empty(), "premature trigger");
        if row["event"]=="dies" {
            events::shock(&mut g,name);
        } else {
            events::attack(&mut g,entered,ai);
        }
    }
    assert!(g.stack.len() > old || !matches!(g.pending(), Decision::Priority { .. }),"missing trigger for {name}");
    let mut height = None;
    for _ in 0..80 {
        if row["setup"] == "spell"
            && height.is_none()
            && !g.stack.iter().any(|i| i.source == entered)
        {
            height = Some(g.stack.len());
        }
        let who = g.pending().player().unwrap();
        let _ = views(
            &g,
            &ids,
            &mem,
            "Constructed",
            who.0 + 1,
            true,
            &Selection::default(),
        );
        if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
            assert!(ai || commands.is_empty(), "{name} pending {commands:?}");
            verify(&g, row, height);
            if row["event"].is_string() { events::check(&g,row,entered); }
            if let Some(hit) = row["dig"].as_str() {
                assert_eq!(g.obj(g.player(A).hand[0]).card.name, hit);
            }
            let observed = json!({"stage":"entry","life":[g.player(A).life,g.player(B).life],
       "hand":g.player(A).hand.len(),"library":g.player(A).library.len(),
       "field":g.battlefield.iter().map(|&id|{
          let c=g.card_view(id);
          json!([g.obj(id).controller.0,g.obj(id).card.name,c.power,c.toughness,g.obj(id).tapped,g.obj(id).damage])
        }).collect::<Vec<_>>()});
            let mut expected = row["expected"].clone();
            if name == "Specter of Mortality" {
                // The pinned snapshot has the unmodified stats. The scripted
                // choice exiles one creature. The AI may decline the optional cost.
                let names = |zone: &[mtg_engine::ObjectId]| {
                    zone.iter().map(|&i| g.obj(i).card.name.clone()).collect::<Vec<_>>()
                };
                assert_eq!(names(&g.player(B).graveyard), ["Storm Crow"]);
                assert!(g.player(B).exile.is_empty());
                if ai && g.player(A).exile.is_empty() {
                    let mut kept = names(&g.player(A).graveyard);
                    kept.sort();
                    assert_eq!(kept, ["Fugitive Wizard", "Holy Day"]);
                } else {
                    assert_eq!(names(&g.player(A).exile), ["Fugitive Wizard"]);
                    assert_eq!(names(&g.player(A).graveyard), ["Holy Day"]);
                    for field in expected["field"].as_array_mut().unwrap() {
                        match field[1].as_str() {
                            Some("Storm Crow") => { field[2] = json!(0); field[3] = json!(1); }
                            Some("Runeclaw Bear") => { field[2] = json!(1); field[3] = json!(1); }
                            _ => (),
                        }
                    }
                }
            }
            let hand = g
                .player(A)
                .hand
                .iter()
                .map(|&i| g.obj(i).card.name.as_str())
                .collect::<Vec<_>>();
            // Loading the complete generated token dependencies changes
            // the seeded choices. Pin this catalog's exact results and
            // independently verify membership in the source spellbook.
            let spellbook_contains = |option: &str| {
                practice::printing(name)
                    .script
                    .split_once("Spellbook$ ")
                    .unwrap()
                    .1
                    .split(" | ")
                    .next()
                    .unwrap()
                    .split(',')
                    .any(|n| n == option)
            };
            match row["seq"].as_u64().unwrap() {
                124 => {
                    assert!(spellbook_contains("Conqueror's Flail"));
                    let equipment = g
                        .battlefield
                        .iter()
                        .copied()
                        .find(|&id| g.obj(id).card.name == "Conqueror's Flail")
                        .unwrap();
                    let host = g
                        .obj(equipment)
                        .attached_to
                        .expect("drafted equipment must attach");
                    assert_eq!(g.obj(host).controller, A);
                    let host_name = &g.obj(host).card.name;
                    if !ai {
                        assert_eq!(host_name, "Storm Crow");
                    }
                    let stats = expected["field"]
                        .as_array_mut()
                        .unwrap()
                        .iter_mut()
                        .find(|c| c[1] == host_name.as_str())
                        .unwrap();
                    // White and blue are the two colors among our permanents.
                    for index in [2, 3] {
                        stats[index] = json!(stats[index].as_i64().unwrap() + 2);
                    }
                    expected["field"].as_array_mut().unwrap().push(json!([
                        0,
                        "Conqueror's Flail",
                        null,
                        null,
                        false,
                        0
                    ]))
                }
                125 => expected["field"].as_array_mut().unwrap().push(json!([
                    0,
                    "Enraging Licid",
                    1,
                    1,
                    false,
                    0
                ])),
                140 => {
                    assert_eq!(hand, ["See the Truth", "Befuddle"]);
                    assert!(hand.iter().all(|n| spellbook_contains(n)));
                    expected["hand"] = json!(2);
                }
                263 => {
                    assert!(g
                        .player(A)
                        .library
                        .iter()
                        .rev()
                        .take(8)
                        .any(|&i| g.obj(i).card.name == "Flametongue Kavu"));
                    expected["library"] = json!(21);
                }
                i @ (233 | 308 | 370 | 446) => {
                    assert_eq!(
                        hand,
                        [match i {
                            233 => "Leeches",
                            308 => "Falkenrath Pit Fighter",
                            370 => "Brushstrider",
                            _ => "Savage Stomp",
                        }]
                    );
                    expected["hand"] = json!(1);
                }
                _ => (),
            }
            assert_eq!(observed, expected, "{name}");
            return;
        }
        let action = if matches!(g.pending(), Decision::Priority { .. }) {
            Action::Pass
        } else if (who != A && row["human_both"] != true) || ai {
            practice::bot(&g, who)
        } else {
            menu_action(frames, replies, row, &g, &ids, &mem, &mut commands, who)
        };
        mem.submit(&mut g, &mut ids, who, action).unwrap();
    }
    panic!("entry did not finish")
}

#[test]
fn entry_resolution() {
    run_entries(include_str!("../entry_cases.jsonl"),500,"ENTRY","entry_resolution");
}

#[test]
fn trigger_resolution() {
    let data = include_str!("../trigger_cases.jsonl");
    run_entries(data, data.lines().count(),"TRIGGER","trigger_resolution");
}

fn run_entries(data: &str, size: usize, tag: &str, case: &str) {
    use std::sync::Arc;
    let pool = Arc::new(mtg_engine::db::CardLibrary::new(practice::catalog_db(&[])));
    let mut db = practice::catalog_db(&[practice::TEST_SHIP.script]);
    let mut frames = Vec::new();
    let receipts = std::env::var_os(format!("MTGB_SA_{tag}_RECEIPTS"));
    let replies: Vec<Value> = receipts
        .as_ref()
        .map(|path| {
            std::fs::read_to_string(path)
                .unwrap()
                .lines()
                .map(|l| serde_json::from_str(l).unwrap())
                .collect()
        })
        .unwrap_or_default();
    let mut failed = Vec::new();
    let mut covered = std::collections::BTreeSet::new();
    for line in data.lines() {
        let row: Value = serde_json::from_str(line).unwrap();
        let name = row["name"].as_str().unwrap();
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let p = practice::printing_by_key(row["key"].as_str().unwrap());
            assert_eq!(p.name, name);
            assert_eq!(p.chain.unwrap().event, "play_entry");
            let mut g = mtg_engine::scenario::build(
                &mut db,
                &serde_json::from_value(row["fixture"].clone()).unwrap(),
            )
            .unwrap();
            if p.script.contains("$ MakeCard") || p.script.contains("$ Draft") {
                g.set_card_library(pool.clone());
            }
            setup(&mut g, &row);
            if row["event"]=="raid" {events::raid(&mut g);}
            resolve(&mut frames, &replies, g.clone(), &row, false);
            resolve(&mut frames, &replies, g, &row, true);
        }));
        if run.is_err() {
            failed.push(name.to_string());
            eprintln!("FAILED ENTRY {} {name}", row["seq"]);
        } else {
            covered.insert(name.to_string());
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
    assert_eq!(covered.len(), size);
    if receipts.is_some() {
        assert_eq!(frames.len(), replies.len());
    }
    if let Some(path) = std::env::var_os(format!("MTGB_SA_{tag}_FRAMES")) {
        use std::io::Write;
        let mut file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
        for f in &frames {
            writeln!(file, "{f}").unwrap();
        }
        file.flush().unwrap();
    }
    if std::env::var_os("MTGB_SA_EVIDENCE").is_some() {
        for name in covered {
            eprintln!("MTGB_CASE\twire::entry_tests::{case}\t{name}");
        }
    }
}

// The standard fixtures include declines and first modes. Exercise nonempty
// target sets, other modes, and the choices belonging to the second seat.
#[test]
fn entry_alternatives() {
    let mut db = practice::catalog_db(&[]);
    let mut frames = Vec::new();
    let receipts = std::env::var_os("MTGB_SA_ALT_RECEIPTS");
    let replies: Vec<Value> = receipts
        .as_ref()
        .map(|path| {
            std::fs::read_to_string(path)
                .unwrap()
                .lines()
                .map(|l| serde_json::from_str(l).unwrap())
                .collect()
        })
        .unwrap_or_default();
    for (seq, commands, buffs) in [
        (49, "choice:1 card:25", "C"),
        (49, "choice:2", ""),
        (56, "choice:0 card:48 card:52 ok", "BS"),
        (170, "card:26", "C"),
        (224, "card:26 card:49 ok", "CB"),
        (251, "choice:1", ""),
        (310, "card:27 card:50 ok", "CB"),
        (344, "choice:0 card:26 card:49 ok", "CB"),
        (358, "card:50", "-"),
        (376, "choice:1 card:25", "C"),
        (376, "choice:2", ""),
        (406, "card:26", "C"),
        (479, "choice:1", ""),
    ] {
        let mut row: Value = include_str!("../entry_cases.jsonl")
            .lines()
            .map(|l| serde_json::from_str::<Value>(l).unwrap())
            .find(|c| c["seq"] == seq)
            .unwrap();
        let mut g = mtg_engine::scenario::build(
            &mut db,
            &serde_json::from_value(row["fixture"].clone()).unwrap(),
        )
        .unwrap();
        setup(&mut g, &row);
        row["human_both"] = json!(true);
        row["commands"] = json!(std::iter::once("card:21")
            .chain(commands.split_whitespace())
            .collect::<Vec<_>>());
        let name = row["name"].clone();
        let expected = &mut row["expected"];
        let field = expected["field"].as_array_mut().unwrap();
        for code in buffs.chars() {
            let n = match code {
                'C' => json!("Storm Crow"),
                'B' | '-' => json!("Runeclaw Bear"),
                _ => name.clone(),
            };
            let c = field.iter_mut().find(|c| c[1] == n).unwrap();
            for col in [2, 3] {
                c[col] = json!(c[col].as_i64().unwrap() + if code == '-' { -1 } else { 1 });
            }
        }
        match seq {
            49 if buffs.is_empty() => field.push(json!([0, "Servo Token", 1, 1, false, 0])),
            251 => {
                field.retain(|c| c[1] != "Lander Token");
                let src = field.iter_mut().find(|c| c[1] == name).unwrap();
                src[2] = json!(4);
                src[3] = json!(3);
            }
            376 => {
                if buffs.is_empty() {
                    field.push(json!([0, "Powerstone Token", null, null, true, 0]));
                }
                expected["life"][0] = json!(30);
            }
            479 => {
                expected["hand"] = json!(0);
            }
            _ => (),
        }

        resolve(&mut frames, &replies, g, &row, false);
    }
    if receipts.is_some() {
        assert_eq!(replies.len(), frames.len())
    }
    if let Some(file) = std::env::var_os("MTGB_SA_ALT_FRAMES") {
        std::fs::write(
            file,
            frames.iter().map(|f| format!("{f}\n")).collect::<String>(),
        )
        .unwrap();
    }
}
