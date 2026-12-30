//! Read-only SA scenario runner. All expected states are computed outside this executable.
#[path = "../tests/support/component_lab.rs"]
mod components;
use mtg_engine::{
    card::CounterKind, scenario, Action, CardDb, Decision, Game, PlayerId, Step, Target,
};
use serde_json::{json, Value};
use std::{
    fs::File,
    io::{self, BufRead, Write},
    panic::{catch_unwind, AssertUnwindSafe},
};
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn aim(g: &Game, v: &Value) -> Target {
    let seat = if v[0] == 0 { A } else { B };
    let ids = match v[1].as_str().unwrap() {
        "player" => return Target::Player(seat),
        "graveyard" => &g.player(seat).graveyard,
        "hand" => &g.player(seat).hand,
        "battlefield" => &g.battlefield,
        _ => panic!("invalid fixture zone"),
    };
    Target::Object(
        *ids.iter()
            .find(|&&id| g.obj(id).owner == seat && g.obj(id).card.name == v[2].as_str().unwrap())
            .expect("missing fixture target"),
    )
}
fn snapshot(g: &Game, s: &Value) -> Value {
    let mut players = vec![];
    for seat in [A, B] {
        let p = g.player(seat);
        let mut state = json!({"life":p.life,"library":p.library.len()});
        for (zone, ids) in [
            ("hand", &p.hand),
            ("graveyard", &p.graveyard),
            ("exile", &p.exile),
        ] {
            let mut names: Vec<_> = ids.iter().map(|&id| g.obj(id).card.name.as_str()).collect();
            names.sort();
            state[zone] = json!(names);
        }
        let mut board = json!({});
        let mut tokens = vec![];
        for &id in &g.battlefield {
            let obj = g.obj(id);
            if obj.controller != seat {
                continue;
            }
            let name = obj.card.name.as_str();
            if s["mana"].as_array().unwrap().iter().any(|x| x == name) {
                continue;
            }
            assert!(!obj.token || obj.owner == seat, "unexpected token owner");
            assert!(board[name].is_null(), "duplicate fixture");
            let card = g.card_view(id);
            let mut kw: Vec<_> = g
                .characteristics(id)
                .keywords
                .iter()
                .map(|k| format!("{k:?}"))
                .filter(|k| s["keywords"].as_array().unwrap().iter().any(|x| x == k))
                .collect();
            kw.sort();
            kw.dedup();
            if obj.token {
                tokens.push(json!([name, card.power, card.toughness, obj.tapped, kw]));
                continue;
            }
            board[name] = json!([
                card.power,
                card.toughness,
                obj.damage,
                obj.tapped,
                obj.counters
                    .get(&CounterKind::P1P1)
                    .copied()
                    .unwrap_or_default(),
                kw
            ]);
            if obj.card.loyalty.is_some() {
                board[name].as_array_mut().unwrap().push(json!(obj
                    .counters
                    .get(&CounterKind::loyalty())
                    .copied()
                    .unwrap_or_default()));
            }
            if obj.owner != seat {
                board[name].as_array_mut().unwrap().push(json!(obj.owner.0));
            }
        }
        state["board"] = board;
        tokens.sort_by_key(|t| t.to_string());
        state["tokens"] = json!(tokens);
        players.push(state);
    }
    json!(players)
}
type Choose = fn(&Game, PlayerId, Action) -> Action;

fn run(db: &mut CardDb, s: &Value, choose: Choose) -> Value {
    let mut g =
        scenario::build(db, &serde_json::from_value(s["fixture"].clone()).unwrap()).unwrap();
    for v in s["tap"].as_array().unwrap() {
        let Target::Object(id) = aim(&g, v) else {
            panic!("tap object")
        };
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
    }
    if let Some(events) = s["events"].as_array() {
        let mut history = Vec::new();
        for event in events {
            let id = g.create_card(
                A,
                db.get(event.as_str().unwrap()).expect("missing event"),
                mtg_engine::Zone::Hand,
            );
            let action = if event == "Forest" {
                Action::PlayLand {
                    card: id,
                    back: false,
                }
            } else {
                Action::cast(id, vec![])
            };
            g.submit(A, choose(&g,A,action)).expect("event action");
            let mut heights = vec![];
            while !g.stack.is_empty() {
                assert!(
                    heights.len() < 80 && matches!(g.pending(), Decision::Priority { .. }),
                    "trigger decision"
                );
                heights.push(g.stack.len());
                let (p, a) = scenario::default_answer(&g).unwrap();
                g.submit(p, a).unwrap();
            }
            assert!(
                matches!(g.pending(), Decision::Priority { .. }),
                "pending event"
            );
            history.push(json!({"stack":heights,"state":snapshot(&g,s)}));
        }
        return json!({"events":history,"reject":[]});
    }
    let src = g.player(A).hand[0];
    let mut cast = Action::cast(src, vec![]);
    let choices = match &mut cast {
        Action::Cast { choices, .. } => choices,
        _ => unreachable!(),
    };
    choices.modes = serde_json::from_value(s["modes"].clone()).unwrap();
    choices.targets = s["targets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|group| {
            group
                .as_array()
                .unwrap()
                .iter()
                .map(|v| aim(&g, v))
                .collect()
        })
        .collect();
    choices.x = s["x"].as_u64().unwrap() as u32;
    choices.additional = s["additional"].as_u64().unwrap_or_default() as usize;
    let trigger = s["body"].is_array();
    let targets = if trigger {
        std::mem::take(&mut choices.targets)
    } else {
        vec![]
    };
    let mut rejects = vec![];
    if let Some(life) = s["payLife"].as_i64() {
        let mut short = s["fixture"].clone();
        short["players"][0]["life"] = json!(life - 1);
        let mut test = scenario::build(db, &serde_json::from_value(short).unwrap()).unwrap();
        rejects.push(test.submit(A, cast.clone()).is_err());
    }
    if s["price"].is_array() {
        let Target::Object(id) = aim(&g, &s["price"]) else {
            unreachable!()
        };
        let (pool, count) = g.cost_pick_pool(A, &cast, 0).expect("additional cost pool");
        assert!(count == 1 && pool.contains(&id), "price not offered");
        let mut bad = cast.clone();
        let Action::Cast { choices, .. } = &mut bad else {
            unreachable!()
        };
        choices.cost_picks = vec![vec![
            match aim(&g, &json!([1, "battlefield", "Runeclaw Bear"])) {
                Target::Object(o) => o,
                _ => unreachable!(),
            },
        ]];
        rejects.push(g.clone().submit(A, bad).is_err());
        rejects.push(g.clone().submit(A, cast.clone()).is_err());
        let Action::Cast { choices, .. } = &mut cast else {
            unreachable!()
        };
        choices.cost_picks = vec![vec![id]];
    }
    for v in s["reject"].as_array().unwrap() {
        if trigger {
            continue;
        }
        let mut bad = cast.clone();
        let Action::Cast { choices, .. } = &mut bad else {
            unreachable!()
        };
        match v[0].as_str().unwrap() {
            "modes" => choices.modes = serde_json::from_value(v[1].clone()).unwrap(),
            "group" => {
                choices.targets[v[1].as_u64().unwrap() as usize] = v[2]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|x| aim(&g, x))
                    .collect()
            }
            _ => panic!("invalid control"),
        }
        rejects.push(g.clone().submit(A, bad).is_err());
    }
    if s["mana"].as_array().unwrap().len() > 0 {
        let mut poor = g.clone();
        for id in poor.battlefield.clone() {
            if poor.obj(id).controller == A
                && s["mana"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|v| v == poor.obj(id).card.name.as_str())
            {
                std::sync::Arc::make_mut(&mut poor.objects[id.0 as usize]).tapped = true;
            }
        }
        rejects.push(poor.submit(A, cast.clone()).is_err());
    }
    g.submit(A, choose(&g, A, cast)).expect("cast rejected");
    assert_eq!(g.stack.len(), 1, "initial stack");
    if let Some(title) = s["price"][2].as_str() {
        let count = g
            .player(A)
            .graveyard
            .iter()
            .filter(|&&id| g.obj(id).card.name == title)
            .count();
        let prior = s["fixture"]["players"][0]["graveyard"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|x| *x == title)
            .count();
        assert_eq!(count, prior + 1, "not paid at submission");
    }
    let mut height = Vec::new();
    let mut picked = 0;
    for _ in 0..80 {
        if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
            break;
        }
        if let Decision::PickTargets {
            player, options, ..
        } = g.pending()
        {
            assert!(
                trigger && player == A && picked < targets.len(),
                "unexpected target decision"
            );
            let chosen = targets[picked].clone();
            assert!(chosen.iter().all(|t| options.contains(t)), "missing option");
            for v in s["reject"].as_array().unwrap() {
                let bad: Vec<_> = v[2]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|x| aim(&g, x))
                    .collect();
                if bad.len() == 1 {
                    assert!(!options.contains(&bad[0]), "illegal option")
                }
                rejects.push(
                    g.clone()
                        .submit(player, Action::PickTargets { targets: bad })
                        .is_err(),
                );
            }
            g.submit(player, choose(&g,player,Action::PickTargets { targets: chosen }))
                .expect("trigger targets");
            picked += 1;
            continue;
        }
        assert!(
            matches!(g.pending(), Decision::Priority { .. }),
            "needs another decision"
        );
        if trigger && height.len() == 2 && !targets.is_empty() {
            assert_eq!(
                g.stack.last().unwrap().targets,
                targets,
                "trigger aimed at wrong target"
            );
            if s["automatic"] == true {
                assert_eq!(picked, 0, "unexpected manual target");
                picked = targets.len();
            }
        }
        height.push(g.stack.len());
        let (p, a) = scenario::default_answer(&g).unwrap();
        g.submit(p, a).unwrap();
    }
    assert!(g.stack.is_empty() && picked == targets.len(), "stalled");
    let mut result = json!({"reject":rejects,"resolved":snapshot(&g,s),"stack":height});
    if s["late"] == true {
        let id = g.create_card(A, db.get("Memnite").unwrap(), mtg_engine::Zone::Hand);
        g.submit(A, Action::cast(id, vec![])).unwrap();
        for _ in 0..2 {
            let (p, a) = scenario::default_answer(&g).unwrap();
            g.submit(p, a).unwrap();
        }
        assert!(g.stack.is_empty(), "late trigger");
        result["late"] = snapshot(&g, s);
    }
    if let Some(remove) = s["remove"].as_str() {
        let victim = aim(
            &g,
            &json!([0, "battlefield", s["fixture"]["players"][0]["hand"][0]]),
        );
        let id = g.create_card(
            A,
            db.get(remove).expect("missing removal fixture"),
            mtg_engine::Zone::Hand,
        );
        g.submit(A, Action::cast(id, vec![victim]))
            .expect("remove continuous source");
        for _ in 0..2 {
            let (p, a) = scenario::default_answer(&g).unwrap();
            g.submit(p, a).unwrap();
        }
        assert!(g.stack.is_empty(), "unexpected removal trigger");
        result["removed"] = snapshot(&g, s);
    }
    if s["expiry"] == true {
        for _ in 0..120 {
            if g.active == B && g.step == Step::Main1 {
                break;
            }
            let (p, a) = scenario::default_answer(&g).unwrap();
            g.submit(p, a).unwrap();
        }
        assert!(g.active == B && g.step == Step::Main1, "cleanup stalled");
        result["end"] = snapshot(&g, s);
    }
    result
}
fn main() {
    execute(None)
}

pub fn execute(choose: Option<Choose>) {
    std::panic::set_hook(Box::new(|_| {}));
    let mut output = io::BufWriter::new(io::stdout().lock());
    // Resolve implicit keyword and nested dungeon dependencies from the pinned
    // archive. The engine loads only referenced definitions. Never touch runtime data.
    let tokens: std::collections::BTreeMap<String, String> = serde_json::from_reader(
        File::open(std::env::var_os("MTGB_SA_DIAGNOSTIC_TOKENS").expect("missing token index"))
            .unwrap(),
    )
    .unwrap();
    let base: Vec<_> = mtgb_sa::CARDS
        .iter()
        .filter(|c| {
            matches!(
                c.name,
                "Island"
                    | "Plains"
                    | "Swamp"
                    | "Mountain"
                    | "Forest"
                    | "Gigantosaurus"
                    | "Runeclaw Bear"
                    | "Bone Saw"
                    | "Holy Day"
                    | "Memnite"
                    | "Ornithopter"
                    | "Fervor"
                    | "Vampire Noble"
                    | "Storm Crow"
                    | "Fugitive Wizard"
                    | "Scion of Ugin"
                    | "Whitesun's Passage"
                    | "Jace, Memory Adept"
                    | "Disenchant"
                    | "Unsummon"
                    | "Amrou Kithkin"
                    | "Sledding Otter-Penguin"
                    | "Sleek Schooner"
                    | "Azorius Guildgate"
                    | "Dimir Guildgate"
                    | "Gruul Guildgate"
            )
        })
        .map(|c| c.script)
        .collect();
    for row in io::BufReader::new(File::open(std::env::args().nth(1).unwrap()).unwrap()).lines() {
        let data: Value = serde_json::from_str(&row.unwrap()).unwrap();
        let mut rec = json!({"id":data["id"]});
        let mut done = 0;
        let component = data["plan"].is_object();
        let script = if component {
            data["plan"]["script"].as_str().unwrap()
        } else {
            data["script"].as_str().unwrap()
        };
        let probe = catch_unwind(AssertUnwindSafe(|| {
            let mut db = CardDb::from_texts(base.iter().copied().chain([script]));
            for (key, text) in &tokens {
                db.add_token_script(key, text);
            }
            for t in mtgb_sa::token_specs() {
                db.add_token_script(t.key, t.script);
            }
            if component {
                let mut errors = Vec::new();
                for (index, sample) in data["samples"].as_array().unwrap().iter().enumerate() {
                    if data["plan"]["mode"] == "context" && !data["plan"]["program"].is_array() {
                        let outcome = catch_unwind(AssertUnwindSafe(|| {
                            components::check(&mut db, &data["plan"], sample)
                        }));
                        if let Err(e) = outcome {
                            let why = e
                                .downcast_ref::<String>()
                                .map(String::as_str)
                                .or_else(|| e.downcast_ref::<&str>().copied())
                                .unwrap_or("native error");
                            errors.push(format!("[{index}] {why}"));
                            continue;
                        }
                    } else {
                        components::check(&mut db, &data["plan"], sample);
                    }
                    done += 1;
                }
                if !errors.is_empty() {
                    panic!("{}", errors.join(" | "));
                }
                return Value::Null;
            }
            run(&mut db, &data["scenario"], choose.unwrap_or(|_, _, action| action))
        }));
        match probe {
            Ok(state) => rec["actual"] = state,
            Err(e) => {
                rec["error"] = json!(e
                    .downcast_ref::<String>()
                    .map(String::as_str)
                    .or_else(|| e.downcast_ref::<&str>().copied())
                    .unwrap_or("native error"))
            }
        }
        if component {
            rec = json!({"id":data["id"],"done":done,"error":rec["error"]});
        }
        if choose.is_some() && !component {
            rec["menu"] = json!(true);
        }
        writeln!(output, "{rec}").unwrap();
    }
}
