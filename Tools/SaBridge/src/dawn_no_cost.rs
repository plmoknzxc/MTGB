//! No mana cost. Exercise the hand action, then the actual free cast or
//! splice choice. Run the same position independently through the bot.
use super::*;
use mtg_engine::{card::CounterKind, decision::AltCast, Target, Zone};

pub(super) fn drive(mut g: Game, row: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    let id = g.player(A).hand[0];
    let splice = row["name"] == "Evermind";
    let host = if splice {
        let ritual = g.create_card(
            A,
            practice::catalog_db(&[]).get("Desperate Ritual").unwrap(),
            Zone::Hand,
        );
        g.refresh();
        ritual
    } else {
        id
    };
    for bot in [true, false] {
        let mut g = g.clone();
        let mut ids = practice::Printings::default();
        let mut mem = LibraryMemory::default();
        ids.set_fixture(id, row["key"].as_str().unwrap());
        let initial = if bot {
            practice::bot(&g, A)
        } else {
            choose(&g, host, id, row, frames, replies)
        };
        if splice {
            assert!(
                matches!(&initial,Action::Cast{card,choices} if *card==host&&choices.splice==[id]),
                "{initial:?}"
            );
        } else {
            assert!(
                matches!(&initial,Action::Activate{source,..} if *source==id),
                "{initial:?}"
            );
        }
        mem.submit(&mut g, &mut ids, A, initial).unwrap();
        let mut spell = g.obj(host).moved_to.unwrap();
        if !splice {
            assert_eq!(g.obj(spell).zone, Zone::Exile);
            let counter = CounterKind::Named("TIME".into());
            let mut left = 4;
            assert_eq!(g.obj(spell).counters.get(&counter), Some(&left));
            for _ in 0..350 {
                if g.cast_window().is_some() {
                    break;
                }
                let (actor, a) = mtg_engine::scenario::default_answer(&g).unwrap();
                mem.submit(&mut g, &mut ids, actor, a).unwrap();
                let next = g.obj(spell).counters.get(&counter).copied().unwrap_or(0);
                if next != left {
                    assert_eq!(next + 1, left);
                    left = next;
                }
            }
            assert_eq!(left, 0);
            assert_eq!(g.cast_window().unwrap().card, spell);
            let free = if bot {
                practice::bot(&g, A)
            } else {
                choose(&g, spell, id, row, frames, replies)
            };
            assert!(
                matches!(&free,Action::Cast{card,choices} if *card==spell&&choices.alt==Some(AltCast::Free)
 &&(row["name"]!="Ancestral Vision"||choices.targets==[vec![Target::Player(A)]])),
                "{free:?}"
            );
            mem.submit(&mut g, &mut ids, A, free).unwrap();
            spell = g.obj(spell).moved_to.unwrap();
        }
        assert_eq!(g.obj(spell).zone, Zone::Stack);
        let before = [A, B].map(|p| (g.player(p).hand.clone(), g.player(p).library.len()));
        for _ in 0..30 {
            if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
                break;
            }
            let who = g.pending().player().unwrap();
            let a = if matches!(g.pending(), Decision::Priority { .. }) {
                Action::Pass
            } else {
                practice::bot(&g, who)
            };
            mem.submit(&mut g, &mut ids, who, a).unwrap();
        }
        assert!(g.stack.is_empty());
        assert_eq!(g.obj(g.obj(spell).moved_to.unwrap()).zone, Zone::Graveyard);
        if splice {
            assert!(g.player(A).hand.contains(&id));
            assert_eq!(g.player(A).pool.counts(), [0, 0, 0, 3, 0, 0]);
        }
        for ((hand, library), p) in before.into_iter().zip([A, B]) {
            let wheel = row["name"] == "Wheel of Fate";
            let draw = if wheel {
                7
            } else if p == B {
                0
            } else if splice {
                1
            } else {
                3
            };
            let after = g.player(p);
            assert_eq!(after.library.len() + draw, library);
            if wheel {
                assert_eq!(after.hand.len(), 7);
                for c in hand {
                    assert_eq!(g.obj(g.obj(c).moved_to.unwrap()).zone, Zone::Graveyard);
                }
            } else {
                assert_eq!(after.hand.len(), hand.len() + draw);
            }
        }
    }
}

fn choose(
    g: &Game,
    host: ObjectId,
    id: ObjectId,
    row: &Value,
    frames: &mut Vec<Value>,
    replies: &[Value],
) -> Action {
    let mut sel = Selection::default();
    let mut ids = practice::Printings::default();
    let key = row["key"].as_str().unwrap();
    ids.set_fixture(id, key);
    for _ in 0..6 {
        let m = practice::menu(g, &sel, false).unwrap();
        let option = match m.kind {
            "InputPassPriority" => format!("card:{}", host.0 + 1),
            "dialog" => {
                assert!(m.choices[0].label.contains("延缓"));
                "choice:0".into()
            }
            "InputConfirm" => {
                assert!(m.message.contains("延缓"));
                "yes".into()
            }
            "InputSelectTargets" => "player:1".into(),
            "InputSelectCardsFromList" => {
                assert!(m.message.contains("通联古咒") && m.message.contains("{1}{U}"));
                if sel.cards.is_empty() {
                    format!("card:{}", id.0 + 1)
                } else {
                    "ok".into()
                }
            }
            _ => panic!("unexpected menu {}", m.kind),
        };
        let pos = m
            .choices
            .iter()
            .position(|c| c.key == option)
            .unwrap_or_else(|| {
                panic!(
                    "missing {} {:?}",
                    option,
                    m.choices.iter().map(|c| &c.label).collect::<Vec<_>>()
                )
            });
        let op = match m.kind {
            "InputPassPriority" => "cast",
            "InputSelectTargets" => "target",
            _ => "mode",
        };
        let options = m
            .choices
            .iter()
            .map(|c| {
                let mut opt = json!({"id":c.key,"label":c.label});
                if m.kind == "InputSelectCardsFromList" && c.key == format!("card:{}", id.0 + 1) {
                    opt["card"] = card(g, &ids, &g.card_view_for(id, A), "Hand");
                    opt["selected"] = json!(sel.cards.contains(&id));
                }
                opt
            })
            .collect::<Vec<_>>();
        let mut view = views(
            g,
            &ids,
            &LibraryMemory::default(),
            "Constructed",
            1,
            true,
            &sel,
        )
        .remove(0);
        let seq = frames.len() + 1;
        let mut req = json!({"seat":1,"playerSeat":1,"kind":m.kind,"message":m.message,"requestId":seq,"options":options});
        if op != "cast" {
            req["sourceCardId"] = json!(host.0 + 1);
            req["sourceCard"] = card(
                g,
                &ids,
                &g.card_view_for(host, A),
                if g.obj(host).zone == Zone::Exile {
                    "Exile"
                } else {
                    "Hand"
                },
            );
            req["minCount"] = json!(usize::from(m.kind != "InputSelectCardsFromList"));
            req["maxCount"] = json!(1);
        }
        view["request"] = req;
        view["awaitingInput"] = json!(true);
        frames.push(json!({"seq":seq,"name":row["name"],"result":{"view":view,"index":pos,"key":key,"option":option,"operation":op}}));
        let pos = if replies.is_empty() {
            pos
        } else {
            let r = &replies[seq - 1];
            assert_eq!(r["name"], row["name"]);
            assert_eq!(r["key"], key);
            assert_eq!(r["seq"], seq);
            assert_eq!(r["error"], "");
            assert_eq!(r["calls"], 1);
            assert_eq!(r["index"], pos);
            r["index"].as_u64().unwrap() as usize
        };
        match m.choices[pos].answer.clone() {
            Answer::HandMenu(h) => sel.hand_menu = h,
            Answer::Aim(obj, alt) => sel.aiming = Some((obj, alt)),
            Answer::Toggle(obj) => sel.cards.push(obj),
            Answer::Submit(a)
                if sel.splice.is_none() && !practice::splice_pool(g, A, &a).is_empty() =>
            {
                sel.splice = Some(a)
            }
            Answer::Submit(a) => return a,
            _ => panic!("unhandled {option}"),
        }
    }
    panic!("stalled no-cost menu")
}
