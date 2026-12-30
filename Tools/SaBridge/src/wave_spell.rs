//! End-to-end replay of the spell menus. A selected target or cost is not
//! a cast until the complete action has been accepted by the game.
use super::*;
const B: PlayerId = PlayerId(1);

fn object(g: &Game, title: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&i| g.obj(i).card.name == title)
        .expect(title)
}

pub(super) fn request(
    g: &Game,
    source: ObjectId,
    ids: &practice::Printings,
    sel: &Selection,
    m: &practice::Menu,
) -> (&'static str, Value) {
    if let Some(id) = practice::entry_followup::source(g) {
        return ("followup", followup_request(g, id, ids, sel, m, A).unwrap());
    }
    let mut options = vec![];
    for c in &m.choices {
        let mut opt = json!({"id":c.key,"label":c.label});
        if m.kind == "InputSelectTargets" {
            if let Some(id) = c.key.strip_prefix("card:") {
                let id = ObjectId(id.parse::<u32>().unwrap() - 1);
                assert!(g.battlefield.contains(&id));
                opt["card"] = card(g, ids, &g.card_view_for(id, A), "Battlefield");
            }
        }
        options.push(opt);
    }
    let mut req =
        json!({"seat":1,"playerSeat":1,"kind":m.kind,"message":m.message,"options":options});
    if let Decision::Allocate {
        spec,
        suggested,
        purpose,
        ..
    } = g.pending()
    {
        let amounts = sel.amounts.as_ref().unwrap_or(&suggested);
        let assigned = amounts.iter().sum::<i32>();
        match purpose {
            Purpose::DivideDamage|Purpose::DivideCounters=>{
                req["message"] = json!(if matches!(purpose,Purpose::DivideDamage){"分配 · damage"}else{"分配 · counters"});
                req["selectionPurpose"] = json!("genericAmount");
            }
            Purpose::ManaCombination=>return ("mode",req),
            _=>panic!("unexpected allocation"),
        }
        req["maxCount"] = json!(spec.total);
        req["remainingCount"] = json!(spec.total - assigned);
        req["selectedCount"] = json!(assigned);
        req["allocations"]=json!(spec.targets.iter().enumerate().map(|(i,t)|match t{
 Target::Player(p)=>json!({"id":i,"amount":amounts[i],"targetKind":"player","playerSeat":p.0+1,"targetId":p.0+1}),
 Target::Object(id)=>json!({"id":i,"amount":amounts[i],"targetKind":"card","targetId":id.0+1,"card":card(g,ids,&g.card_view_for(*id,A),"Battlefield")})
 }).collect::<Vec<_>>());
        return ("amount", req);
    }
    if m.kind == "InputPassPriority" {
        return ("cast", req);
    }
    req["sourceCard"] = card(g, ids, &g.card_view_for(source, A), "Hand");
    req["sourceCardId"] = json!(source.0 + 1);
    if sel.hand_menu.is_some() {
        return ("mode", req);
    }
    assert_eq!(m.kind, "InputSelectTargets");
    req["abilityKind"] = json!("spell");
    let min = usize::from(!m.choices.iter().any(|c| c.key == "ok"));
    req["minCount"] = json!(min);
    req["maxCount"] = json!(1);
    req["remainingCount"] = json!(min);
    ("target", req)
}

fn pick(g: &Game, s: u64, src: ObjectId, m: &practice::Menu, sel: &Selection) -> usize {
    let card_key = |i: ObjectId| format!("card:{}", i.0 + 1);
    let key = if m.kind == "InputPassPriority" {
        card_key(src)
    } else if let Decision::PickCards { min: 2, max: 2, .. } = g.pending() {
        assert_eq!(s, 1017);
        if sel.cards.len() < 2 {
            return m
                .choices
                .iter()
                .position(|c| matches!(c.answer,Answer::Toggle(i) if !sel.cards.contains(&i)))
                .expect("library card");
        }
        "confirm-cards".into()
    } else if matches!(g.pending(), Decision::Allocate { .. }) {
        "confirm-amount".into()
    } else {
        match s {
            1000 => match sel.new_targets.len() {
                0 => "player:2".into(),
                1 => card_key(object(g, "Rumbling Baloth")),
                _ => "ok".into(),
            },
            1005 if sel.hand_menu.is_some() => "choice:1".into(),
            1005 => card_key(object(g, "Rumbling Baloth")),
            1007 => "player:2".into(),
            1011 => card_key(object(g, "Storm Crow")),
            1012 | 1019 => format!("stack:{}", g.stack_item_object(0).unwrap().0 + 1),
            1014 => card_key(object(g, "Island")),
            1015 => card_key(object(
                g,
                if sel.first_target.is_some() {
                    "Runeclaw Bear"
                } else {
                    "Rumbling Baloth"
                },
            )),
            _ => panic!("{s}: unexpected menu {} {:?}", m.kind, g.pending()),
        }
    };
    m.choices
        .iter()
        .position(|c| c.key == key)
        .unwrap_or_else(|| {
            panic!(
                "missing {key} in {:?}",
                m.choices.iter().map(|c| &c.key).collect::<Vec<_>>()
            )
        })
}

pub(super) fn play(mut game: Game, row: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    let key = row["key"].as_str().unwrap();
    let s = row["seq"].as_u64().unwrap();
    let mut ids = practice::Printings::default();
    let mut mem = LibraryMemory::default();
    let source = game.player(A).hand[0];
    assert_eq!(game.obj(source).card.name, row["name"]);
    ids.set_fixture(source, key);
    if matches!(s, 1012 | 1019) {
        let shock = game.player(B).hand[0];
        mem.submit(&mut game, &mut ids, A, Action::Pass).unwrap();
        mem.submit(
            &mut game,
            &mut ids,
            B,
            Action::cast(shock, vec![Target::Player(A)]),
        )
        .unwrap();
        mem.submit(&mut game, &mut ids, B, Action::Pass).unwrap();
    }
    let mut sel = Selection::default();
    let mut cast = false;
    for _ in 0..64 {
        let who = game.pending().player().unwrap();
        if cast && matches!(game.pending(), Decision::Priority { .. }) {
            if game.stack.is_empty() {
                assert!(game
                    .player(A)
                    .graveyard
                    .iter()
                    .any(|&i| game.obj(i).card.name == row["name"]));
                if s == 1000 {
                    let damage = game.obj(object(&game, "Rumbling Baloth")).damage;
                    assert!((1..=2).contains(&damage));
                    assert_eq!(30 - game.player(B).life + damage, 3);
                } else if s == 1005 {
                    assert_eq!(game.player(A).life, 28);
                    assert!(game
                        .player(B)
                        .graveyard
                        .iter()
                        .any(|&i| game.obj(i).card.name == "Rumbling Baloth"));
                } else {
                    super::super::wave_attack::simple(&mut game, s, row["name"].as_str().unwrap());
                }
                return;
            }
            mem.submit(&mut game, &mut ids, who, Action::Pass).unwrap();
            continue;
        }
        if who != A {
            let action = practice::bot(&game, who);
            mem.submit(&mut game, &mut ids, who, action).unwrap();
            continue;
        }
        let m = practice::menu(&game, &sel, false).unwrap();
        let mut view = views(&game, &ids, &mem, "Constructed", 1, true, &sel).remove(0);
        let (op, mut req) = request(&game, source, &ids, &sel, &m);
        let pos = pick(&game, s, source, &m, &sel);
        let seq = frames.len() + 1;
        let option = &m.choices[pos].key;
        req["requestId"] = json!(seq);
        assert_eq!(req["options"][pos]["id"], *option);
        view["request"] = req;
        view["awaitingInput"] = json!(true);
        frames.push(json!({"seq":seq,"name":row["name"],"result":{"view":view,"index":pos,"key":key,"option":option,"operation":op}}));
        if !replies.is_empty() {
            let reply = &replies[seq - 1];
            assert_eq!(reply["name"], row["name"]);
            assert_eq!(reply["key"], key);
            assert_eq!(reply["seq"], seq);
            assert_eq!(reply["error"], "");
            assert_eq!(reply["calls"], 1);
            assert_eq!(reply["index"], pos);
        }
        match m.choices[pos].answer.clone() {
            Answer::Submit(action) => {
                if !cast {
                    assert!(matches!(action,Action::Cast{card,..} if card==source));
                    let mut poor = game.clone();
                    for id in poor.battlefield.clone() {
                        if poor.obj(id).controller == A {
                            std::sync::Arc::make_mut(&mut poor.objects[id.0 as usize]).tapped =
                                true;
                        }
                    }
                    assert!(poor.submit(A, action.clone()).is_err(), "no mana");
                    cast = true;
                }
                mem.submit(&mut game, &mut ids, who, action).unwrap();
                sel = Selection::default();
            }
            Answer::Aim(id, alt) => sel.aiming = Some((id, alt)),
            Answer::HandMenu(id) => {
                sel = Selection {
                    hand_menu: id,
                    ..Default::default()
                }
            }
            Answer::AimAmount(action) => {
                sel = Selection {
                    aiming: Some((source, false)),
                    variable: Some(action),
                    ..Default::default()
                }
            }
            Answer::AimSecond(id, first) => {
                sel = Selection {
                    aiming: Some((id, false)),
                    first_target: Some(first),
                    ..Default::default()
                }
            }
            Answer::Toggle(id) => sel.cards.push(id),
            Answer::PickNewTarget(t) => sel.new_targets.push(t),
            _ => panic!("unhandled {option}"),
        }
    }
    panic!("spell failed to resolve")
}
