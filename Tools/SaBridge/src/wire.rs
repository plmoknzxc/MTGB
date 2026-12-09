use crate::practice::{self, Answer, Deck, Selection};
use mtg_engine::view::CardView;
use mtg_engine::{Decision, Game, ObjectId, PlayerId, Step, Target};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    fs,
    io::{self, BufRead, Write},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Start {
    session: String,
    seed: u64,
    first_player_seat: u8,
    starting_life: i32,
    decks: Vec<Deck>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Input {
    #[serde(rename = "type")]
    kind: String,
    session: String,
    #[serde(default)]
    seat: u8,
    #[serde(default)]
    request_id: u64,
    option: Option<String>,
    order: Option<Vec<u32>>,
}
fn phase(step: Step) -> &'static str {
    match step {
        Step::Untap => "UNTAP",
        Step::Upkeep => "UPKEEP",
        Step::Draw => "DRAW",
        Step::Main1 => "MAIN1",
        Step::BeginCombat => "COMBAT_BEGIN",
        Step::DeclareAttackers => "COMBAT_DECLARE_ATTACKERS",
        Step::DeclareBlockers => "COMBAT_DECLARE_BLOCKERS",
        Step::FirstStrikeDamage | Step::CombatDamage => "COMBAT_DAMAGE",
        Step::EndCombat => "COMBAT_END",
        Step::Main2 => "MAIN2",
        Step::End => "END_OF_TURN",
        Step::Cleanup => "CLEANUP",
    }
}
fn card(g: &Game, c: &CardView, zone: &str) -> Value {
    let p = practice::printing(&c.name);
    let land = g.obj(c.id).def.types.has(mtg_engine::card::CardType::Land);
    let field = |k: &str| {
        p.script
            .lines()
            .find_map(|l| l.strip_prefix(k))
            .unwrap_or("")
    };
    let cost = if land {
        String::new()
    } else {
        field("ManaCost:")
            .split_whitespace()
            .map(|m| format!("{{{m}}}"))
            .collect()
    };
    let combat = g.combat.as_ref();
    let defender = combat
        .and_then(|b| b.attackers.iter().find(|(id, _)| *id == c.id))
        .and_then(|(_, t)| match t {
            Target::Player(p) => Some(p.0 + 1),
            _ => None,
        });
    let blocks: Vec<u32> = combat
        .into_iter()
        .flat_map(|b| b.blocks.iter())
        .filter(|(b, _)| *b == c.id)
        .map(|(_, a)| a.0 + 1)
        .collect();
    json!({"id":c.id.0+1, "name":c.name, "printingKey":format!("M10/{}",p.number), "zone":zone,
        "ownerSeat":c.owner.0+1, "land":land, "creature":c.power.is_some(), "tapped":c.tapped,
        "power":c.power.unwrap_or(0),"toughness":c.toughness.unwrap_or(0),"damage":c.damage,
        "manaCost":cost, "currentType":field("Types:"),"currentRules":field("Oracle:"),
        "namedCards":if zone=="Battlefield" && !c.face_down {g.memory(c.id).map(|m|m.named.as_slice()).unwrap_or_default()}else{&[]},
        "hasSicknessState":zone=="Battlefield" && c.power.is_some(),"summoningSick":zone=="Battlefield" && c.power.is_some() && g.summoning_sick_for_abilities(c.id),
        "attacking":defender.is_some(),"defenderKind":"player","defenderId":defender.unwrap_or(0),
        "blocking":!blocks.is_empty(),"blockedAttackerIds":blocks})
}
fn views(g: &Game, actor: u8, can_respond: bool, selection: &Selection) -> Vec<Value> {
    (0..2).map(|i| {
        let v = g.view_for(PlayerId(i));
        let players:Vec<_> = v.seats.iter().map(|s| {
            let cards = |cs:&[CardView],zone:&str| cs.iter().map(|c|card(g,c,zone)).collect::<Vec<_>>();
            let field:Vec<_> = v.battlefield.iter().filter(|c| c.controller == s.id).map(|c| {
                let mut v = card(g,c,"Battlefield");
                if let Some((_,p))=selection.attackers.iter().find(|(a,_)|*a==c.id) { v["attacking"]=true.into(); v["defenderId"]=(p.0+1).into(); }
                if let Some((_,a))=selection.blocks.iter().find(|(b,_)|*b==c.id) {
                    v["blocking"]=true.into();v["blockedAttackerIds"]=json!([a.0+1]);
                }
                v
            }).collect();
            json!({"seat":s.id.0+1,"targetId":s.id.0+1,"controllingSeat":s.id.0+1,"life":s.life,"eliminated":s.lost,
                "handCount":s.hand_count,"libraryCount":s.library_count,"hand":cards(s.hand.as_deref().unwrap_or_default(),"Hand"),
                "battlefield":field,"graveyardCards":cards(&s.graveyard,"Graveyard"),"graveyard":s.graveyard.iter().map(|c|&c.name).collect::<Vec<_>>(),
                "exileCount":s.exile.len(),"exileCards":cards(&s.exile,"Exile"),"manaPool":s.mana_pool})
        }).collect();
        let stack:Vec<_> = v.stack.iter().rev().map(|s|json!({"id":s.source.id.0+1,"kind":if s.is_spell {"spell"} else {"ability"},"source":card(g,&s.source,if s.is_spell {"Stack"} else {"Battlefield"}),
            "description":practice::printing(&s.source.name).zh,"controllerSeat":s.controller.0+1,"castFrom":if s.is_spell {"Hand"} else {""},"targets":[]})).collect();
        json!({"seat":i+1,"formatId":"none","turn":v.turn,"turnSeat":v.active.0+1,"firstPlayerSeat":g.first_player.0+1,
            "phase":phase(v.step),"prioritySeat":actor,"canRespond":i+1==actor && can_respond,"players":players,
            "stackCount":stack.len(),"stack":stack.iter().map(|s|&s["description"]).collect::<Vec<_>>(),"stackItems":stack})
    }).collect()
}
fn emit(v: Value) -> io::Result<()> {
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, &v)?;
    out.write_all(b"\n")?;
    out.flush()
}
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let config = fs::read_to_string(std::env::args_os().nth(1).ok_or("缺少开局配置")?)?;
    let start: Start = serde_json::from_str(config.trim_start_matches('\u{feff}'))?;
    if start.starting_life != 20 || !(1..=2).contains(&start.first_player_seat) {
        return Err("无效的 SA 练习设置".into());
    }
    let mut g = practice::start(
        &start.decks,
        start.seed,
        PlayerId(start.first_player_seat - 1),
    )?;
    let mut seq = 0u64;
    let mut context = 1u64;
    let mut selection = Selection::default();
    let input = io::stdin();
    let mut lines = input.lock().lines();
    loop {
        let pending = g.pending();
        if let Decision::GameOver { winners } = pending {
            emit(
                json!({"type":"ended","session":start.session,"winnerSeat":winners.first().map_or(0,|w|w.0+1),"views":views(&g,0,false,&Selection::default())}),
            )?;
            // Keep stdout alive until the client has processed the final frame.
            for line in lines {
                if serde_json::from_str::<Input>(&line?)?.kind == "shutdown" {
                    break;
                }
            }
            return Ok(());
        }
        let who = pending.player().ok_or("缺少行动者")?;
        if who.0 == 1 {
            g.submit(who, practice::bot(&g, who))?;
            continue;
        }
        if matches!(&pending,Decision::DeclareAttackers{candidates,..} if candidates.is_empty()) {
            g.submit(
                who,
                mtg_engine::Action::DeclareAttackers { attackers: vec![] },
            )?;
            continue;
        }
        let menu = practice::menu(&g, &selection)?;
        seq += 1;
        let options: Vec<_> = menu
            .choices
            .iter()
            .map(|c| {
                let mut option = json!({"id":c.key,"label":c.label});
                match &c.answer {
                    Answer::Submit(mtg_engine::Action::NameCard { name }) => {
                        option["cardName"] = name.as_str().into()
                    }
                    Answer::Toggle(id) => option["selected"] = selection.cards.contains(id).into(),
                    Answer::Block(b, a) => {
                        option["defenderId"] = (b.0 + 1).into();
                        option["attackerId"] = (a.0 + 1).into();
                        option["selected"] = selection.blocks.contains(&(*b, *a)).into();
                    }
                    Answer::Attacker(id, target) => {
                        option["attackerId"] = (id.0 + 1).into();
                        if let Some(p) = target {
                            option["defenderKind"] = "player".into();
                            option["defenderId"] = (p.0 + 1).into();
                        }
                    }
                    _ => {}
                }
                if menu.kind == "InputLondonMulligan" && c.key == "ok" {
                    option["disabled"] = (selection.cards.len() != menu.bottom).into();
                }
                option
            })
            .collect();
        let can_respond = menu.choices.iter().any(|c| {
            matches!(
                c.answer,
                Answer::Submit(
                    mtg_engine::Action::Cast { .. }
                        | mtg_engine::Action::PlayLand { .. }
                        | mtg_engine::Action::Activate { .. }
                )
            )
        });
        let mut frame = json!({"type":"request","session":start.session,"request":{"requestId":seq,"contextId":context,"remainingCount":menu.bottom.saturating_sub(selection.cards.len()),"selectedCount":selection.cards.len(),
            "seat":1,"playerSeat":1,"kind":menu.kind,"message":menu.message,"options":options},"views":views(&g,1,can_respond,&selection)});
        // Fill existing MTGB widgets from the acting seat's own visible cards.
        let own_view = &frame["views"][who.0 as usize];
        let hand = &own_view["players"][who.0 as usize]["hand"];
        let battlefield = own_view["players"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|p| p["battlefield"].as_array().into_iter().flatten());
        match &pending {
            Decision::NameCard { source, .. } => {
                frame["request"]["selectionPurpose"] = "cardName".into();
                if let Some(src) = source {
                    frame["request"]["sourceCardId"] = (src.0 + 1).into();
                }
            }
            Decision::PickCards { min, max, .. } => {
                let mut req = frame["request"].clone();
                req["minCount"] = (*min).into();
                req["maxCount"] = (*max).into();
                req["remainingCount"] = min.saturating_sub(selection.cards.len()).into();
                for (option, choice) in req["options"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .zip(&menu.choices)
                {
                    if let Answer::Toggle(id) = choice.answer {
                        let visible = hand
                            .as_array()
                            .into_iter()
                            .flatten()
                            .chain(battlefield.clone())
                            .find(|c| c["id"] == id.0 + 1)
                            .ok_or("选牌对象在本席不可见")?;
                        option["card"] = visible.clone();
                    }
                }
                frame["request"] = req;
            }
            Decision::Allocate {
                source,
                spec,
                suggested,
                ..
            } => {
                let mut req = frame["request"].clone();
                let amounts = selection.amounts.as_ref().unwrap_or(suggested);
                let assigned = amounts.iter().sum::<i32>();
                req["selectionPurpose"] = "combatDamage".into();
                req["maxCount"] = spec.total.into();
                req["remainingCount"] = (spec.total - assigned).into();
                req["selectedCount"] = assigned.into();
                if let Some(id) = source {
                    if let Some(c) = battlefield.clone().find(|c| c["id"] == id.0 + 1) {
                        req["sourceCard"] = c.clone();
                    }
                }
                let mut recipients = vec![];
                for (i, target) in spec.targets.iter().enumerate() {
                    let mut row = json!({"id":i,"amount":amounts[i]});
                    match target {
                        Target::Player(p) => {
                            row["targetKind"] = "player".into();
                            row["playerSeat"] = (p.0 + 1).into();
                            row["targetId"] = (p.0 + 1).into();
                        }
                        Target::Object(id) => {
                            row["targetKind"] = "card".into();
                            row["targetId"] = (id.0 + 1).into();
                            row["card"] = battlefield
                                .clone()
                                .find(|c| c["id"] == id.0 + 1)
                                .ok_or("伤害分配对象不在战场")?
                                .clone();
                        }
                    }
                    if let Some(lethal) = spec.lethal.get(i) {
                        row["hasLethal"] = true.into();
                        row["lethal"] = (*lethal).into();
                    }
                    recipients.push(row);
                }
                req["allocations"] = recipients.into();
                frame["request"] = req;
            }
            _ => {}
        }
        emit(frame.clone())?;
        loop {
            let Some(line) = lines.next() else {
                return Ok(());
            };
            let response: Input = serde_json::from_str(line?.trim_start_matches('\u{feff}'))?;
            if response.session != start.session {
                continue;
            }
            if response.kind == "shutdown" {
                return Ok(());
            }
            if response.seat != 1 {
                continue;
            }
            if response.kind == "concede" {
                g.concede(who)?;
                break;
            }
            let choice = menu
                .choices
                .iter()
                .position(|c| Some(&c.key) == response.option.as_ref());
            let group = response.order.as_deref().unwrap_or_default();
            let valid = choice.filter(|&i| {
                if options[i]["disabled"]==true { return false; }
                if group.is_empty() { return true; }
                let Answer::Attacker(primary, target)=menu.choices[i].answer else { return false; };
                group.contains(&(primary.0+1)) && group.iter().enumerate().all(|(k,n)| {
                    !group[..k].contains(n) && menu.choices.iter().any(|c| matches!(c.answer, Answer::Attacker(id,p) if id.0+1==*n && p==target))
                })
            });
            if response.kind != "respond" || response.request_id != seq || valid.is_none() {
                emit(json!({"type":"rejected","session":start.session,"error":"stale-request"}))?;
                emit(frame.clone())?;
                continue;
            }
            match menu.choices[valid.unwrap()].answer.clone() {
                Answer::Submit(a) => {
                    g.submit(who, a)?;
                    context += 1;
                    selection = Selection::default();
                }
                Answer::BeginBottom => selection.keeping = true,
                Answer::Attacker(id, target) => {
                    let single = [id.0 + 1];
                    for n in if group.is_empty() { &single[..] } else { group } {
                        let attacker = ObjectId(*n - 1);
                        selection.attackers.retain(|(a, _)| *a != attacker);
                        if let Some(p) = target {
                            selection.attackers.push((attacker, p));
                        }
                    }
                }
                Answer::Team(team) => selection.attackers = team,
                Answer::Toggle(id) => {
                    if let Some(pos) = selection.cards.iter().position(|c| *c == id) {
                        selection.cards.remove(pos);
                    } else {
                        selection.cards.push(id);
                    }
                }
                Answer::SetAmounts(amounts) => selection.amounts = Some(amounts),
                Answer::Block(b, a) => {
                    let same = selection.blocks.contains(&(b, a));
                    selection.blocks.retain(|(id, _)| *id != b);
                    if !same {
                        selection.blocks.push((b, a));
                    }
                }
            }
            break;
        }
    }
}
