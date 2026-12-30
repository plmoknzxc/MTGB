//! Offline diagnostic. The seat projection, priority menu and bot come from the shipping worker.
#![allow(dead_code)]
#[path = "../src/arrange.rs"]
mod arrange;
#[path = "../src/cycling.rs"]
mod cycling;
#[path = "../src/payment.rs"]
mod payment;
#[path = "support/play_choices.rs"]
mod play_choices;
#[path = "../src/practice.rs"]
mod practice;
mod wire {
    include!("../src/wire.rs");
    pub fn first(g: &Game) -> Value {
        let mut ids = practice::Printings::default();
        for &id in &g.battlefield {
            if !g.obj(id).token {
                continue;
            }
            let n = g.obj(id).card.name.trim_end_matches(" Token");
            let (source, key, zh) = match n {
                "Zombie" => ("Diregraf Horde", "b_2_2_zombie_decayed", "灵俑"),
                "Food" => ("Eastfarthing Farmer", "c_a_food_sac", "食品"),
                _ => panic!("unexpected token {n}"),
            };
            let parent = *g
                .battlefield
                .iter()
                .find(|&&o| g.obj(o).card.name == source)
                .unwrap();
            static TEMPLATES: std::sync::OnceLock<std::collections::BTreeMap<String, String>> =
                std::sync::OnceLock::new();
            let templates = TEMPLATES.get_or_init(|| {
                serde_json::from_reader(
                    std::fs::File::open(
                        std::path::Path::new(&std::env::args().nth(1).unwrap()).join("tokens.json"),
                    )
                    .unwrap(),
                )
                .unwrap()
            });
            let script = templates[key].as_str();
            ids.tokens.insert(
                id,
                (
                    ids.key(g, parent),
                    practice::TokenSpec {
                        key,
                        script,
                        zh,
                        child: None,
                        keywords: "",
                        rule: practice::printing(source).self_trigger,
                        colors: if n == "Zombie" { 4 } else { 0 },
                    },
                ),
            );
        }
        views(
            g,
            &ids,
            &LibraryMemory::default(),
            "Constructed",
            1,
            true,
            &Selection::default(),
        )
        .remove(0)
    }
}
use mtg_engine::{scenario, Action, Decision, Game, PlayerId, Step};
use serde_json::{json, Value};
use std::{
    fs::File,
    io::{BufRead, BufReader, Write},
    panic::{catch_unwind, AssertUnwindSafe},
    path::Path,
};
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn project(g: &Game, row: &Value) -> Value {
    let hand = g.player(A).hand[0];
    let key = format!("card:{}", hand.0 + 1);
    let menu = practice::menu(g, &Default::default(), false).unwrap();
    assert_eq!(menu.kind, "InputPassPriority");
    let index = menu
        .choices
        .iter()
        .position(|c| c.key == key)
        .expect("cast not offered");
    assert!(
        matches!(&menu.choices[index].answer, practice::Answer::Submit(Action::Cast{card,..}) if *card==hand),
        "not direct"
    );
    let mut view = wire::first(g);
    let options: Vec<_> = menu
        .choices
        .iter()
        .map(|c| json!({"id":c.key,"label":c.label}))
        .collect();
    view["request"] = json!({"seat":1,"playerSeat":1,"kind":menu.kind,"message":menu.message,"requestId":row["seq"],"options":options});
    view["awaitingInput"] = true.into();
    assert_eq!(view["players"][0]["hand"][0]["printingKey"], row["key"]);
    json!({"seq":row["seq"],"key":row["key"],"name":row["name"],"view":view,"index":index})
}

// Replay the actual choices on an unmodified checkout. Neither engine supplies the other's decisions.
fn advance(g: &mut Game, reference: &mut stock::Game, p: PlayerId, action: Action) {
    advance_ui(g, reference, p, action, None);
}
fn advance_ui(
    g: &mut Game,
    reference: &mut stock::Game,
    p: PlayerId,
    action: Action,
    trace: Option<&mut play_choices::Trace>,
) {
    let original = serde_json::from_value(json!(action)).expect("incompatible action");
    reference
        .submit(stock::PlayerId(p.0), original)
        .expect("upstream rejected");
    g.submit(p, action).expect("worker rejected");
    // The patched client shows revealed cards even if none can be taken.
    // Stock SA skips exactly this forced acknowledgement. Compare immediately afterwards.
    if let Decision::PickCards {
        player,
        source: Some(id),
        purpose: mtg_engine::decision::Purpose::Dig,
        options,
        min: 0,
        max: 0,
    } = g.pending()
    {
        if options.is_empty() && json!(g.pending()) != json!(reference.pending()) {
            assert!(matches!(
                g.obj(id).card.name.as_str(),
                "Nessian Game Warden" | "Harald, King of Skemfar" | "Pulsar Squadron Ace"
            ));
            let empty = Action::PickCards { cards: vec![] };
            let ack = if let Some(t) = trace.filter(|t| t.interactive) {
                assert_eq!(player, A);
                t.followup(g, id, Some(empty))
            } else {
                empty
            };
            g.submit(player, ack).expect("empty reveal");
        }
    }
    assert!(
        json!(g.pending()) == json!(reference.pending()),
        "pending decision mismatch {:?} / {:?}",
        g.pending(),
        reference.pending()
    );
}

fn compare(g: &Game, reference: &stock::Game) {
    for seat in [0, 1] {
        let p = PlayerId(seat);
        let q = stock::PlayerId(seat);
        let mut a = json!(g.view_for(p));
        let mut b = json!(reference.view_for(q));
        // The worker may enumerate more example actions. Actual choices are checked at submission.
        for v in [&mut a, &mut b] {
            v.as_object_mut().unwrap().remove("legalActions");
        }
        for key in a
            .as_object()
            .unwrap()
            .keys()
            .chain(b.as_object().unwrap().keys())
        {
            assert!(a[key] == b[key], "upstream mismatch: {key}");
        }
        assert_eq!(
            g.player(p)
                .library
                .iter()
                .map(|&id| g.obj(id).card.name.as_str())
                .collect::<Vec<_>>(),
            reference
                .player(q)
                .library
                .iter()
                .map(|&id| reference.obj(id).card.name.as_str())
                .collect::<Vec<_>>()
        );
    }
}

fn step(g: &mut Game, reference: &mut stock::Game) {
    let p = g.pending().player().expect("no pending player");
    let a = practice::bot(g, p);
    advance(g, reference, p, a);
}

fn play(
    g: &mut Game,
    reference: &mut stock::Game,
    row: &Value,
    index: Option<usize>,
    mut trace: Option<&mut play_choices::Trace>,
) -> Value {
    let hand = g.player(A).hand[0];
    let cast = if let Some(index) = index {
        let m = practice::menu(g, &Default::default(), false).unwrap();
        let practice::Answer::Submit(a) = m.choices[index].answer.clone() else {
            panic!("not submit")
        };
        a
    } else {
        practice::bot(g, A)
    };
    assert!(
        matches!(&cast,Action::Cast{card,..} if *card==hand),
        "wrong cast"
    );
    let mut poor = g.clone();
    for id in poor
        .battlefield
        .clone()
        .into_iter()
        .filter(|&id| g.obj(id).controller == A)
    {
        std::sync::Arc::make_mut(&mut poor.objects[id.0 as usize]).tapped = true;
    }
    assert!(poor.submit(A, cast.clone()).is_err(), "cast without mana");
    let previous = g.stack.len();
    advance(g, reference, A, cast);
    assert_eq!(g.stack.len(), previous + 1);
    for _ in 0..2 {
        step(g, reference);
    }
    let name = row["name"].as_str().unwrap();
    let source = *g
        .battlefield
        .iter()
        .find(|&&id| g.obj(id).controller == A && g.obj(id).card.name == name)
        .expect("did not enter");
    let v = g.card_view(source);
    assert_eq!(json!(v.power), row["power"]);
    assert_eq!(json!(v.toughness), row["toughness"]);
    if row["fresh"] == true {
        assert!(
            g.stack.len() > previous || !matches!(g.pending(), Decision::Priority { .. }),
            "entry trigger absent"
        );
        let mut stack_after_trigger = None;
        for _ in 0..64 {
            if row["setup"] == "spell"
                && stack_after_trigger.is_none()
                && !g.stack.iter().any(|entry| entry.source == source)
            {
                stack_after_trigger = Some(g.stack.len());
            }
            if row["seq"] == 463 && matches!(g.pending(), Decision::PickTargets { .. }) {
                let mut probe = g.clone();
                let action = Action::PickTargets {
                    targets: vec![mtg_engine::Target::Object(source)],
                };
                probe
                    .submit(A, action)
                    .expect("optional attachment rejected");
                for _ in 0..12 {
                    if probe.stack.is_empty()
                        && matches!(probe.pending(), Decision::Priority { .. })
                    {
                        break;
                    }
                    let p = probe.pending().player().unwrap();
                    let a = practice::bot(&probe, p);
                    probe.submit(p, a).unwrap();
                }
                assert!(
                    probe
                        .battlefield
                        .iter()
                        .any(|&i| probe.obj(i).card.name == "Bone Saw"
                            && probe.obj(i).attached_to == Some(source)),
                    "failed to equip"
                );
            }
            if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
                compare(g, reference);
                play_choices::verify(g, row, stack_after_trigger);
                if let Some(hit) = row["dig"].as_str() {
                    assert_eq!(g.player(A).hand.len(), 1);
                    assert_eq!(g.obj(g.player(A).hand[0]).card.name, hit);
                }
                if row["miss"] == true {
                    assert!(g.player(A).hand.is_empty());
                }
                return json!({"stage":"entry","life":[g.player(A).life,g.player(B).life],
                    "hand":g.player(A).hand.len(),"library":g.player(A).library.len(),
                    "field":g.battlefield.iter().map(|&id|{
                        let c=g.card_view(id);
                        json!([g.obj(id).controller.0,g.obj(id).card.name,c.power,c.toughness,g.obj(id).tapped,g.obj(id).damage])
                    }).collect::<Vec<_>>()});
            }
            if let Some(trace) = trace.as_deref_mut() {
                let player = g.pending().player().unwrap();
                let action = if player != A {
                    practice::bot(g, player)
                } else if trace.interactive && matches!(g.pending(), Decision::Priority { .. }) {
                    Action::Pass
                } else {
                    let plan = (!trace.interactive || trace.receipts.is_none())
                        .then(|| practice::bot(g, player));
                    trace.answer(g, plan)
                };
                advance_ui(g, reference, player, action, Some(trace));
            } else {
                step(g, reference);
            }
        }
        panic!("entry loop");
    }
    assert!(g.stack.is_empty());
    for _ in 0..160 {
        if g.active == A && g.turn > 5 && g.step == Step::Main2 {
            // Both the current and following combat occur before this checkpoint.
            let swings = if practice::printing(name)
                .script
                .lines()
                .any(|s| s == "K:Haste")
            {
                2
            } else {
                1
            };
            let damage =
                swings * row["power"].as_i64().unwrap() * if row["double"] == true { 2 } else { 1 };
            assert_eq!(g.player(B).life as i64, 30 - damage, "combat damage");
            assert_eq!(
                g.player(A).life as i64,
                30 + if row["lifelink"] == true { damage } else { 0 },
                "life"
            );
            compare(g, reference);
            return json!({"stage":"combat","damage":damage});
        }
        step(g, reference);
    }
    panic!("combat loop");
}

fn caught(f: impl FnOnce() -> Value) -> Value {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|e| {
        let text = e
            .downcast_ref::<String>()
            .map(|s| s.as_str())
            .or_else(|| e.downcast_ref::<&str>().copied())
            .unwrap_or("panic");
        json!({"error":text})
    })
}
fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let args: Vec<_> = std::env::args().collect();
    let folder = Path::new(&args[1]);
    let export = matches!(
        args[2].as_str(),
        "frames" | "choice_frames" | "decision_frames"
    );
    let interactive = args[2].starts_with("decision_");
    let choices = interactive || args[2].starts_with("choice_");
    let mut db = mtgb_sa::catalog_db(&[]);
    let sources: Vec<String> =
        serde_json::from_reader(File::open(folder.join("reference.json")).unwrap()).unwrap();
    if choices && !interactive {
        db = mtgb_sa::catalog_db(
            &sources
                .iter()
                .filter(|s| s.starts_with("Name:Atmospheric Greenhouse\n"))
                .map(String::as_str)
                .collect::<Vec<_>>(),
        );
    }
    let mut original = stock::CardDb::from_texts(sources.iter().map(String::as_str));
    let tokens: std::collections::BTreeMap<String, String> =
        serde_json::from_reader(File::open(folder.join("tokens.json")).unwrap()).unwrap();
    for (key, text) in &tokens {
        db.add_token_script(key, text);
        original.add_token_script(key, text);
    }
    let clicks: Value = if export {
        Value::Null
    } else {
        serde_json::from_reader(File::open(folder.join("clicks.json")).unwrap()).unwrap()
    };
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for line in BufReader::new(File::open(folder.join("cases.jsonl")).unwrap()).lines() {
        let row: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let result = caught(|| {
            let g = scenario::build(
                &mut db,
                &serde_json::from_value(row["fixture"].clone()).unwrap(),
            )
            .unwrap();
            if export && !choices {
                return project(&g, &row);
            }
            let reference = stock::scenario::build(
                &mut original,
                &serde_json::from_value(row["fixture"].clone()).unwrap(),
            )
            .unwrap();
            let click = &clicks[row["name"].as_str().unwrap()];
            if choices {
                let (mut g, mut reference) = (g, reference);
                play_choices::setup(&mut g, &mut reference, &row);
                let mut trace = play_choices::Trace {
                    actions: vec![],
                    assisted: vec![],
                    interactive,
                    cast_key: row["key"].clone(),
                    sequence: row["seq"].as_u64().unwrap()
                        + if interactive && row["miss"] == true {
                            500
                        } else {
                            0
                        },
                    receipts: (!export).then_some(click),
                };
                let human = caught(|| {
                    let index = trace.hand(&g, &row);
                    let v = play(
                        &mut g.clone(),
                        &mut reference.clone(),
                        &row,
                        Some(index),
                        Some(&mut trace),
                    );
                    if !export {
                        assert_eq!(
                            click.as_array().unwrap().len(),
                            trace.actions.len(),
                            "unused Unity responses"
                        );
                    }
                    v
                });
                let ai = caught(|| play(&mut g, &mut reference, &row, None, None));
                return json!({"human":human,"ai":ai,"steps":trace.actions,"assisted":trace.assisted});
            }
            let human = caught(|| {
                play(
                    &mut g.clone(),
                    &mut reference.clone(),
                    &row,
                    Some(click.as_u64().expect("no click") as usize),
                    None,
                )
            });
            let ai = caught(|| play(&mut g.clone(), &mut reference.clone(), &row, None, None));
            json!({"human":human,"ai":ai})
        });
        writeln!(
            out,
            "{}",
            json!({"seq":row["seq"],"name":row["name"],"result":result})
        )
        .unwrap();
    }
}
