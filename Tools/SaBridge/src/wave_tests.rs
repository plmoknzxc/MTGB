//! Script-specific rule assertions plus independent client choice replay.
use super::*;
const A: PlayerId = PlayerId(0);

#[path = "wave_spell.rs"]
mod spells;
pub(super) fn client(game: Game, row: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    if matches!(
        row["seq"].as_u64().unwrap(),
        1000 | 1001 | 1005 | 1007 | 1011 | 1012 | 1014 | 1015 | 1017 | 1019
    ) {
        return spells::play(game, row, frames, replies);
    }
    drive(game, row, frames, replies, pick, verify);
}

fn verify(game: &Game, row: &Value) {
    if row["lane"] == "spell_cost" {
        super::cost_tests::resolved(game, row);
    } else if row["seq"].as_u64().unwrap() >= 12041 {
        super::solar_tests::resolved(game, row);
    } else if row["seq"].as_u64().unwrap() >= 11198 {
        super::orbit_tests::resolved(game, row);
    } else if row["seq"].as_u64().unwrap() >= 10698 {
        super::pulse_tests::resolved(game, row);
    } else if row["seq"].as_u64().unwrap() >= 8950 {
        super::nova_tests::resolved(game, row);
    } else if row["seq"].as_u64().unwrap() >= 7500 {
        super::delta_tests::resolved(game, row);
    } else if row["seq"].as_u64().unwrap() >= 7000 {
        super::river_tests::resolved(game, row);
    } else if row["seq"].as_u64().unwrap() >= 6500 {
        super::brook_tests::resolved(game, row);
    } else if row["seq"].as_u64().unwrap() >= 6000 {
        super::tide_tests::resolved(game, row);
    } else if row["seq"].as_u64().unwrap() >= 5000 {
        super::crest_tests::resolved(game, row);
    } else if row["seq"].as_u64().unwrap() >= 4000 {
        super::leap_tests::resolved(game, row);
    } else if row["seq"].as_u64().unwrap() >= 3500 {
        super::stride_tests::resolved(game, row);
    } else if row["seq"].as_u64().unwrap() >= 3000 {
        super::surge_tests::resolved(game, row);
    }
    if row["lane"] == "spell" && row["seq"].as_u64().unwrap() < 5000 {
        super::burst_tests::spell::resolved(game, row);
    }
    // Check the result of the actual client selections independently
    // of the direct engine path.
    match row["seq"].as_u64() {
        Some(2085) => {
            let a = game.player(A);
            assert_eq!((a.library.len(), a.exile.len()), (10, 3));
            assert!(a.exile.iter().all(|&id| game.obj(id).card.name == "Storm Crow"));
        }
        Some(2312) => {
            let a = game.player(A);
            assert_eq!((a.hand.len(), a.library.len(), a.life), (2, 12, 32));
        }
        _ => (),
    }
}

fn pick(game: &Game, row: &Value, m: &practice::Menu, sel: &Selection) -> Option<usize> {
    if row["lane"] == "spell_cost" {
        None
    } else if row["seq"].as_u64().unwrap() >= 12041 {
        super::solar_tests::pick(game, row, m, sel)
    } else if row["seq"].as_u64().unwrap() >= 11198 {
        super::orbit_tests::pick(game, row, m, sel)
    } else if row["seq"].as_u64().unwrap() >= 10698 {
        super::pulse_tests::pick(game, row, m, sel)
    } else if row["seq"].as_u64().unwrap() >= 8950 {
        super::nova_tests::pick(game, row, m, sel)
    } else if row["seq"].as_u64().unwrap() >= 7500 {
        super::delta_tests::pick(game, row, m, sel)
    } else if row["seq"].as_u64().unwrap() >= 7000 {
        super::river_tests::pick(game, row, m, sel)
    } else if row["seq"].as_u64().unwrap() >= 6500 {
        super::brook_tests::pick(game, row, m, sel)
    } else if row["seq"].as_u64().unwrap() >= 6000 {
        super::tide_tests::pick(game, row, m, sel)
    } else if row["seq"].as_u64().unwrap() >= 5000 {
        super::crest_tests::pick(game, row, m, sel)
    } else if row["seq"].as_u64().unwrap() >= 4000 {
        super::leap_tests::pick(game, row, m, sel)
    } else if row["seq"].as_u64().unwrap() >= 3500 {
        super::stride_tests::pick(game, row, m, sel)
    } else if row["seq"].as_u64().unwrap() >= 3000 {
        super::surge_tests::pick(game, row, m, sel)
    } else {
        super::burst_tests::pick(game, row, m, sel)
    }
}

// The diagnostic caller supplies its own checks. The release path always
// runs the per-batch selection policy and effect assertions above.
pub(crate) fn drive(
    game: Game, row: &Value, frames: &mut Vec<Value>, replies: &[Value],
    select: fn(&Game, &Value, &practice::Menu, &Selection) -> Option<usize>,
    resolved: fn(&Game, &Value),
) {
    drive_with_printings(game, row, frames, replies, practice::Printings::default(), select, resolved);
}

pub(super) fn drive_with_printings(
    mut game: Game, row: &Value, frames: &mut Vec<Value>, replies: &[Value],
    mut ids: practice::Printings,
    select: fn(&Game, &Value, &practice::Menu, &Selection) -> Option<usize>,
    resolved: fn(&Game, &Value),
) {
    let mut submitted = false;
    let key = row["key"].as_str().unwrap();
    let mut mem = LibraryMemory::default();
    let source = if row["mesa_setup"]=="from_graveyard"{game.player(A).graveyard[0]}else{game.player(A).hand[0]};
    assert_eq!(game.obj(source).card.name, row["name"]);
    ids.set_fixture(source, key);
    // The soldier tokens were created before this fixture captured its first frame.
    if row["name"] == "For the Common Good" {
        let template = mtgb_sa::token_specs().find(|t|t.key=="w_1_1_soldier").unwrap();
        for &id in &game.battlefield {
            if game.obj(id).token && game.obj(id).card.name=="Soldier Token" {
                ids.tokens.insert(id,("CMR/41", template));
            }
        }
    }
    let mut sel = Selection::default();
    let has_subgame = matches!(row["name"].as_str(),
        Some("Shahrazad" | "Enter the Dungeon" | "The Countdown Is at One"));
    for tick in 0..100 {
        if submitted && row["name"]=="One with Death" && matches!(game.pending(), Decision::GameOver{..}) {
            assert!(matches!(game.pending(),Decision::GameOver{ref winners} if winners==&[PlayerId(1)]));
            return;
        }
        let who = game.pending().player().unwrap();
        if submitted && matches!(game.pending(), Decision::Priority { .. }) && !(row["seq"].as_u64().unwrap()>=28572 && game.cast_window().is_some()) && !((row["lane"]=="cast" && row["seq"].as_u64().unwrap()>=4000 || (row["lane"]=="spell" || row["lane"]=="response") && row["seq"].as_u64().unwrap()>=5000) && game.cast_window().is_some()) {
            // An empty stack during the embedded game is not resolution.
            if game.stack.is_empty() && (!has_subgame || game.player(A).graveyard.iter().any(|&id|game.obj(id).card.name==row["name"])) {
                if row["name"] == "Shahrazad" {
                    assert_eq!((game.player(A).life, game.player(PlayerId(1)).life), (20,10));
                }
                resolved(&game, row);
                return;
            }
            mem.submit(&mut game, &mut ids, who, Action::Pass).unwrap();
            continue;
        }
        if who != A {
            let a = practice::bot(&game, who);
            mem.submit(&mut game, &mut ids, who, a).unwrap();
            continue;
        }
        let menu = practice::menu(&game, &sel, false).unwrap_or_else(|e| panic!("{e}: {:?}", game.pending()));
        let m = &menu;
        let mut view = views(&game, &ids, &mem, "Constructed", 1, true, &sel).remove(0);
        let (op, mut req) = if matches!(game.pending(), Decision::Mulligan{..}) {
            assert!(has_subgame && submitted);
            if row["name"] != "Shahrazad" {
                let starting = if row["name"] == "Enter the Dungeon" { 5 } else { 1 };
                assert_eq!((game.player(A).life, game.player(PlayerId(1)).life), (starting, starting));
            }
            assert_eq!(m.kind, "InputMulligan");
            let options=m.choices.iter().map(|c|json!({"id":c.key,"label":c.label})).collect::<Vec<_>>();
            ("mulligan",json!({"seat":1,"playerSeat":1,"kind":m.kind,"message":m.message,"options":options}))
        } else if let Decision::PickCards { purpose: mtg_engine::decision::Purpose::CleanupDiscard, min, max, .. }=game.pending() {
            // A player can have more than seven cards in the embedded game.
            let options=m.choices.iter().map(|c| {
                let mut opt=json!({"id":c.key,"label":c.label});
                if let Answer::Toggle(id)=c.answer {
                    assert!(game.player(who).hand.contains(&id));
                    opt["card"]=card(&game,&ids,&game.card_view_for(id,who),"Hand");
                    opt["selected"]=sel.cards.contains(&id).into();
                }
                opt
            }).collect::<Vec<_>>();
            ("followup",json!({"seat":1,"playerSeat":1,"kind":m.kind,"message":m.message,
                "options":options,"minCount":min,"maxCount":max,"selectedCount":sel.cards.len(),
                "remainingCount":min.saturating_sub(sel.cards.len())}))
        } else if row["name"]=="Graveyard Dig" && m.kind=="InputSelectCardsFromList" {
            let options=m.choices.iter().map(|c|{
                let mut opt=json!({"id":c.key,"label":c.label});
                if let Answer::Toggle(id)=c.answer {
                    assert!(game.player(who).graveyard.contains(&id));
                    opt["card"]=card(&game,&ids,&game.card_view_for(id,who),"Graveyard");
                    opt["selected"]=sel.cards.contains(&id).into();
                }
                opt
            }).collect::<Vec<_>>();
            assert_eq!(m.tap_limit,Some(2));
            ("followup",json!({"seat":1,"playerSeat":1,"kind":m.kind,"message":m.message,
                "sourceCardId":source.0+1,"sourceCard":card(&game,&ids,&game.card_view_for(source,A),"Hand"),
                "options":options,"minCount":0,"maxCount":2,"selectedCount":sel.cards.len(),"remainingCount":0}))
        } else if matches!(game.pending(), Decision::PickTargets { purpose:Purpose::ChoosePlayer, .. })
            && row["name"] == "1996 World Champion" {
            let Decision::PickTargets { source:Some(id), options, .. } = game.pending() else { unreachable!() };
            assert_eq!(options, [Target::Player(PlayerId(1))]);
            ("target", entry_request(&game, id, &sel, m, &view, 1).unwrap())
        } else if matches!(game.pending(), Decision::PickCards { purpose:Purpose::Dig, .. })
            && row["name"] == "Brazen Boarding" {
            // The creature conjured by excess damage can have its own entry trigger.
            let Decision::PickCards { source:Some(id), .. } = game.pending() else { unreachable!() };
            assert_eq!(game.obj(id).card.name, "Staunch Crewmate");
            ("followup", followup_request(&game, id, &ids, &sel, m, who).unwrap())
        } else if let Some(id) = practice::entry_followup::source(&game) {
            (
                "followup",
                followup_request(&game, id, &ids, &sel, m, who).unwrap(),
            )
        } else if let Some(id) = practice::entry_choice::source(&game) {
            (
                if m.kind == "dialog" { "mode" } else { "target" },
                entry_request(&game, id, &sel, m, &view, 1).unwrap(),
            )
        } else if matches!(game.pending(),Decision::NameCard{..}) {
            let options=m.choices.iter().map(|c|{
                let mut option=json!({"id":c.key,"label":c.label});
                if let Answer::Submit(Action::NameCard{name})=&c.answer {
                    option["cardName"]=name.as_str().into();
                }
                option
            }).collect::<Vec<_>>();
            ("mode",json!({"seat":1,"playerSeat":1,"kind":m.kind,"message":m.message,"selectionPurpose":"cardName","sourceCardId":source.0+1,"options":options,"minCount":1,"maxCount":1}))
        } else if matches!(game.pending(),Decision::Allocate{..}) {
            spells::request(&game,source,&ids,&sel,m)
        } else if tick > 0 && (!submitted || game.cast_window().is_some()
            || row["seq"].as_u64().unwrap()>=28572 && matches!(game.pending(),Decision::PickTargets{purpose:mtg_engine::decision::Purpose::TriggerTargets,..})
            || ((row["lane"]=="spell" || row["lane"]=="response") && row["seq"].as_u64().unwrap()>=5000 && matches!(game.pending(),Decision::PickOptions{purpose:mtg_engine::decision::Purpose::AddOrRemove,..}))
            || ((row["lane"]=="spell" || row["lane"]=="response") && row["seq"].as_u64().unwrap()>=6000 && matches!(game.pending(),Decision::PickTargets{purpose:mtg_engine::decision::Purpose::NewTargets,..}))
            || matches!(game.pending(),Decision::PickOptions{purpose:mtg_engine::decision::Purpose::CastMode,..})
            || matches!(game.pending(),Decision::PickTargets{purpose:mtg_engine::decision::Purpose::Proliferate|mtg_engine::decision::Purpose::CastTargets|mtg_engine::decision::Purpose::NewTargets,..})) {
            let options = m
                .choices
                .iter()
                .map(|c| {
                    let mut opt = json!({"id":c.key,"label":c.label});
                    if let Some(id) = c
                        .key
                        .strip_prefix("card:")
                        .and_then(|v| v.parse::<u32>().ok())
                    {
                        opt["card"] = card(
                            &game,
                            &ids,
                            &game.card_view_for(ObjectId(id - 1), A),
                            match game.obj(ObjectId(id - 1)).zone {
                                mtg_engine::Zone::Graveyard => "Graveyard",
                                mtg_engine::Zone::Exile => "Exile",
                                mtg_engine::Zone::Command if game.virtual_ante().contains(&ObjectId(id-1)) => "Command",
                                _ => "Battlefield",
                            },
                        );
                    }
                    opt
                })
                .collect::<Vec<_>>();
            (
                if sel.aiming.is_some() || m.kind=="InputSelectTargets" {
                    "target"
                } else {
                    "mode"
                },
                json!({"seat":1,"playerSeat":1,"kind":m.kind,"message":m.message,"options":options,"sourceCardId":source.0+1,"sourceCard":card(&game,&ids,&game.card_view_for(source,A),"Hand"),"minCount":1,"maxCount":1}),
            )
        } else if m.kind == "OrderAbilities" {
            let pending = game.trigger_order_candidates(who);
            let mut descriptions = std::collections::BTreeSet::new();
            let options=m.choices.iter().enumerate().map(|(i,c)|match c.answer {
                Answer::TriggerTile(id)=>{
                    assert_eq!(pending[i].source,id);
                    let description=entry_order_text(&game.obj(id).card.name,&pending[i].ability).unwrap_or_else(||panic!("order {:?}",pending[i].ability.nodes[0].effect));
                    // Several creature cards milled together yield one identical trigger each.
                    assert!(descriptions.insert(description)
                        || game.obj(id).card.name=="Explosion of Riches" && description=="对随机选择的目标对手造成5点伤害。"
                        || game.obj(id).card.name=="Call Forth the Tempest" && description=="倾曳"
                        || game.obj(id).card.name=="Conclave Sledge-Captain" && matches!(pending[i].ability.nodes[0].effect,mtg_engine::card::Effect::PutCounter{..})
                        || game.obj(id).card.name=="Consumed by History" && matches!(pending[i].ability.nodes[0].effect,mtg_engine::card::Effect::Tail(_))
                        || game.obj(id).card.name=="Evercoat Ursine" && matches!(pending[i].ability.nodes[0].effect,mtg_engine::card::Effect::Flow(_))
                        || game.obj(id).card.name=="Tresserhorn's Lord, Returned" && matches!(pending[i].ability.nodes[0].effect,mtg_engine::card::Effect::Draw{..})
                        || game.obj(id).card.name=="Stormfront Riders" && matches!(pending[i].ability.nodes[0].effect,mtg_engine::card::Effect::Token{..})
                        || game.obj(id).card.name=="Merchant of Venom" && matches!(pending[i].ability.nodes[0].effect,mtg_engine::card::Effect::PutCounter{..})
                        || game.obj(id).card.name=="They Came from the Pipes" && matches!(pending[i].ability.nodes[0].effect,mtg_engine::card::Effect::Draw{..})
                        || game.obj(id).card.name=="Reckless Blaze" && matches!(pending[i].ability.nodes[0].effect,mtg_engine::card::Effect::AddMana{..})
                        // Each draw for X produces the same counter trigger on the enchanted creature.
                        || game.obj(id).card.name=="Stark's Ingenuity" && description.contains("抓一张牌") && description.contains("+1/+1")
                            && matches!(pending[i].ability.nodes[0].effect,mtg_engine::card::Effect::PutCounter{kind:mtg_engine::card::CounterKind::P1P1,..})
                        || matches!(game.obj(id).card.name.as_str(), "Dreadhound" | "Siege Rhino") && matches!(pending[i].ability.nodes[0].effect,mtg_engine::card::Effect::LoseLife{..})
                        || game.obj(id).card.name=="Zodiark, Umbral God" && matches!(pending[i].ability.nodes[0].effect,mtg_engine::card::Effect::PutCounter{ kind:mtg_engine::card::CounterKind::P1P1,..})
                        || game.obj(id).card.name=="Demon of Dark Schemes" && matches!(pending[i].ability.nodes[0].effect,mtg_engine::card::Effect::PutCounter{..}));
                    json!({"id":c.key,"label":c.label,"ability":{"id":i+1,"kind":"trigger","controllerSeat":1,"source":card(&game,&ids,&game.card_view_for(id,who),"Battlefield"),"description":description}})},
                _=>json!({"id":c.key,"label":c.label})
            }).collect::<Vec<_>>();
            (
                "order",
                json!({"seat":1,"playerSeat":1,"kind":m.kind,"message":m.message,"minCount":options.len()-1,"maxCount":options.len()-1,"options":options}),
            )
        } else {
            assert_eq!(tick, 0, "{} {:?}", m.kind, game.pending());
            assert_eq!(m.kind, "InputPassPriority");
            let options = m
                .choices
                .iter()
                .map(|c| json!({"id":c.key,"label":c.label}))
                .collect::<Vec<_>>();
            (
                "cast",
                json!({"seat":1,"playerSeat":1,"kind":m.kind,"message":m.message,"options":options}),
            )
        };
        let pos = if tick == 0 {
            m.choices
                .iter()
                .position(|c| c.key == format!("card:{}", source.0 + 1))
        } else if let Some(index) = select(&game, row, m, &sel) {
            Some(index)
        } else {
            // Exercise a non-empty choice when legal, then confirm the group.
            let choice = m.choices.iter().position(|c| match &c.answer {
                Answer::SetAmounts(_) if matches!(game.pending(),Decision::PickOptions{purpose:mtg_engine::decision::Purpose::CastMode,..}) => c.key.starts_with("choice:"),
                Answer::AimSecond(..) | Answer::CastPath(_) | Answer::Aim(..)
                | Answer::Pay(_)
                | Answer::ChooseAmount(_)
                | Answer::AimAmount(_) => true,
                Answer::Submit(Action::Cast { card, .. } | Action::PlayLand { card, .. }) => *card == source,
                Answer::Submit(Action::Activate { source: id, .. }) if row["name"].as_str().is_some_and(crate::practice::suspend_only) => *id == source,
                Answer::Submit(_) if !submitted => false,
                Answer::Toggle(id) => !sel.cards.contains(&id),
                Answer::PickNewTarget(t) => !sel.new_targets.contains(&t),
                Answer::Arrange(..) | Answer::Submit(_) | Answer::OrderTriggers => true,
                _ => false,
            });
            if !sel.cards.is_empty() || !sel.new_targets.is_empty() {
                m.choices
                    .iter()
                    .position(|c| matches!(c.answer, Answer::Submit(_)))
                    .or(choice)
            } else {
                choice
            }
        }
        .unwrap_or_else(|| {
            panic!(
                "missing action {:?}",
                m.choices.iter().map(|c| &c.key).collect::<Vec<_>>()
            )
        });
        let seq = frames.len() + 1;
        let option = &m.choices[pos].key;
        req["requestId"] = json!(seq);
        assert_eq!(req["options"][pos]["id"], *option);
        view["request"] = req;
        view["awaitingInput"] = json!(true);
        frames.push(json!({"seq":seq,"name":row["name"],"result":{"view":view,"index":pos,"key":key,"option":option,"operation":op}}));
        let pos = if let Some(reply) = replies.get(seq - 1) {
            assert_eq!(reply["name"], row["name"]);
            assert_eq!(reply["key"], key);
            assert_eq!(reply["seq"], seq);
            assert_eq!(reply["error"], "");
            assert_eq!(reply["calls"], 1);
            assert_eq!(reply["index"], pos);
            reply["index"].as_u64().unwrap() as usize
        } else {
            pos
        };
        match m.choices[pos].answer.clone() {
            Answer::Submit(action) => {
                if !submitted {
                    submitted = true;
                    assert!(
                        matches!(action,Action::Cast{card,..}|Action::PlayLand{card,..} if card==source)
                        || (row["name"].as_str().is_some_and(crate::practice::suspend_only) && matches!(action, Action::Activate{source:id,..} if id==source))
                    );
                    if matches!(action, Action::Cast { .. })
                        && row["cost"].as_u64().unwrap_or(0) > 0
                    {
                        let mut poor = game.clone();
                        for id in poor.battlefield.clone() {
                            if poor.obj(id).controller == A {
                                std::sync::Arc::make_mut(&mut poor.objects[id.0 as usize]).tapped =
                                    true;
                            }
                        }
                        assert!(poor.submit(A, action.clone()).is_err(), "no mana");
                    }
                }
                mem.submit(&mut game, &mut ids, who, action).unwrap();
                sel = Selection::default();
            }
            Answer::Aim(id, alt) => {
                sel = Selection {
                    aiming: Some((id, alt)),
                    ..Default::default()
                }
            }
            Answer::HandMenu(id) => {
                sel = Selection {
                    hand_menu: id,
                    ..Default::default()
                }
            }
            Answer::Pay(a) => {
                sel = Selection {
                    payment: Some(a),
                    ..Default::default()
                }
            }
            Answer::ChooseAmount(a) => {
                sel = Selection {
                    variable: Some(a),
                    ..Default::default()
                }
            }
            Answer::AimAmount(a) => {
                sel = Selection {
                    aiming: Some((source, false)),
                    variable: Some(a),
                    ..Default::default()
                }
            }
            Answer::SetAmounts(counts) => sel.amounts = Some(counts),
            Answer::CastPath(path) => sel = path.selection(),
            Answer::OrderTriggers => {
                let count = m.choices.len() - 1;
                let mut picks: Vec<usize> = if let Some(reply) = replies.get(seq - 1) {
                    reply["order"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_u64().unwrap() as usize - 1)
                        .collect()
                } else {
                    (0..count).collect()
                };
                assert_eq!(
                    picks,
                    (0..count).collect::<Vec<_>>(),
                    "unexpected default order"
                );
                if matches!(
                    game.pending(),
                    Decision::PickOptions {
                        purpose: Purpose::TriggerOrder,
                        ..
                    }
                ) {
                    picks.reverse();
                }
                mem.submit(&mut game, &mut ids, who, Action::PickOptions { picks })
                    .unwrap();
                sel = Selection::default();
            }
            Answer::Arrange(id, index) => {
                sel.piles[index].push(id);
                if let Decision::Arrange { cards, purpose, .. } = game.pending() {
                    if cards.len() == 1 {
                        mem.submit(
                            &mut game,
                            &mut ids,
                            who,
                            crate::arrange::answer(purpose, std::mem::take(&mut sel.piles)),
                        )
                        .unwrap();
                        sel = Selection::default();
                    }
                }
            }
            Answer::AimSecond(id,first)=>sel=Selection{aiming:Some((id,false)),first_target:Some(first),..Default::default()},
            Answer::Toggle(id) => sel.cards.push(id),
            Answer::PickNewTarget(t) => sel.new_targets.push(t),
            _ => panic!("unhandled option {option}"),
        }
    }
    panic!("stalled")
}

#[test]
fn wave_resolution() {
    let mut db = practice::catalog_db(&[]);
    let mut frames = Vec::new();
    let mut names = std::collections::BTreeSet::new();
    let mut failures = Vec::new();
    let replies: Option<Vec<Value>> = std::env::var_os("MTGB_SA_WAVE_RECEIPTS").map(|p| {
        std::fs::read_to_string(p)
            .unwrap()
            .lines()
            .map(|s| serde_json::from_str(s).unwrap())
            .collect()
    });
    let data = include_str!("../wave_cases.jsonl");
    for line in data.lines() {
        let row: Value = serde_json::from_str(line).unwrap();
        let n = row["name"].as_str().unwrap();
        let start = frames.len();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let p = practice::printing_by_key(row["key"].as_str().unwrap());
            assert_eq!(p.name, n);
            assert_eq!(p.chain.unwrap().event, "play_entry");
            let g = mtg_engine::scenario::build(
                &mut db,
                &serde_json::from_value(row["fixture"].clone()).unwrap(),
            )
            .unwrap();
            match row["lane"].as_str().unwrap() {
                "attack" => super::wave_attack::check(g.clone(), &row),
                "zone" => super::wave_zone::check(g.clone(), &row),
                "cost" => super::wave_cost::check(g.clone(), &row),
                _ => panic!("missing scenario"),
            }
            client(g, &row, &mut frames, replies.as_deref().unwrap_or(&[]));
            assert!(frames.len() > start);
        }));
        if result.is_err() {
            frames.truncate(start);
            eprintln!("WAVE_FAILED {n}");
            failures.push(n.to_string())
        } else {
            assert!(names.insert(n.to_string()));
        }
    }
    if let Some(path) = std::env::var_os("MTGB_SA_WAVE_FRAMES") {
        let mut f = io::BufWriter::new(fs::File::create(path).unwrap());
        for frame in &frames {
            writeln!(f, "{frame}").unwrap();
        }
        f.flush().unwrap();
    }
    assert!(failures.is_empty(), "{failures:?}");
    assert!(!names.is_empty());
    if let Some(r) = replies {
        assert_eq!(frames.len(), r.len());
    }
    if std::env::var_os("MTGB_SA_EVIDENCE").is_some() {
        for n in names {
            eprintln!("MTGB_CASE\twire::wave_tests::wave_resolution\t{n}");
        }
    }
}
