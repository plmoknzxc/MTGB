//! Alternate attachment and Adventure branches for ordinary creature entries.
use super::*;
use mtg_engine::Zone;

fn game(db: &mut mtg_engine::CardDb, name: &str) -> Game {
    let mut field = vec!["Runeclaw Bear"];
    for land in ["Island", "Mountain", "Forest", "Swamp", "Plains"] {
        field.extend([land; 3]);
    }
    let fixture=serde_json::from_value(json!({"name":name,"players":[{"hand":[name,"Unsummon"],"battlefield":field,"library":["Forest","Forest"]},{"battlefield":["Wind Drake"],"library":["Island"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
    mtg_engine::scenario::build(db, &fixture).unwrap()
}

fn adventure(g: &Game) {
    let mut db=practice::catalog_db(&["Name:Trial Giant\nManaCost:0\nTypes:Creature Giant\nPT:2/2\nAlternateMode:Adventure\nALTERNATE\nName:Trial Quest\nManaCost:0\nTypes:Instant Adventure\nA:SP$ GainLife | LifeAmount$ 3 | Defined$ You"]);
    for (front, take) in [(true, false), (false, false), (false, true)] {
        let mut h = g.clone();
        let before = h.player(A).life;
        let trial = h.create_card(A, db.get("Trial Giant").unwrap(), Zone::Hand);
        let acts = h.legal_actions_of_card(A, trial);
        let act = acts
            .iter()
            .find(|a| matches!(a,Action::Cast{choices,..}if choices.face.is_none()==front))
            .unwrap_or_else(|| panic!("missing Adventure {acts:?}"))
            .clone();
        h.submit(A, act).unwrap();
        assert_eq!(h.stack.len(), if front { 1 } else { 2 });
        let mut asked = false;
        for _ in 0..50 {
            if h.stack.is_empty() && matches!(h.pending(), Decision::Priority { .. }) {
                break;
            }
            let (who, mut action) = mtg_engine::scenario::default_answer(&h).unwrap();
            if let Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::Optional,
                ..
            } = h.pending()
            {
                asked = true;
                action = Action::PickOptions {
                    picks: vec![usize::from(!take)],
                };
            }
            h.submit(who, action).unwrap();
        }
        assert_eq!(asked, !front);
        assert_eq!(
            h.player(A).life - before,
            if front {
                0
            } else if take {
                6
            } else {
                3
            }
        );
        if front {
            find(&h, "Trial Giant");
        } else {
            assert_eq!(h.player(A).exile.len(), g.player(A).exile.len() + 1);
            let ex = *h.player(A).exile.last().unwrap();
            assert!(h
                .legal_actions_of_card(A, ex)
                .iter()
                .any(|a| matches!(a,Action::Cast{choices,..}if choices.face.is_none())));
        }
    }
}
pub(crate) fn verify(g: &Game, i: u64, name: &str) {
    let (bestow, p, t, k) = match i {
        4018 => (true, 1, 1, Keyword::Flying),
        4024 => (true, 3, 3, Keyword::Trample),
        4025 => (true, 2, 2, Keyword::Vigilance),
        4036 => (true, 2, 2, Keyword::FirstStrike),
        4050 => (false, 1, 4, Keyword::Reach),
        4100 => (true, 3, 3, Keyword::Flying),
        10 => (true, 1, 1, Keyword::Deathtouch),
        15 => (false, 3, 2, Keyword::Trample),
        34 => (true, 1, 1, Keyword::DoubleStrike),
        36 => return adventure(g),
        41 => (true, 1, 1, Keyword::Lifelink),
        56 => (true, 2, 2, Keyword::Reach),
        60 => (false, 0, 0, Keyword::DoubleStrike),
        67 => (true, 2, 2, Keyword::Flying),
        72 => (true, 3, 3, Keyword::Menace),
        73 => (false, 1, 1, Keyword::Haste),
        _ => return,
    };
    let regular = find(g, name);
    assert_eq!(g.obj(regular).attached_to, None);
    assert!(g.card_view(regular).keywords.contains(&k));
    let mut db = practice::catalog_db(&[]);
    let mut h = game(&mut db, name);
    let hand = h.player(A).hand[0];
    let host = find(&h, "Runeclaw Bear");
    if !bestow {
        h.submit(A, Action::cast(hand, vec![])).unwrap();
        settle(&mut h);
    }
    let object = if bestow { hand } else { find(&h, name) };
    let acts = h.legal_actions_of_card(A, object);
    let target = |c: &mtg_engine::Choices| {
        c.targets
            .iter()
            .flatten()
            .copied()
            .eq([Target::Object(host)])
    };
    let a = acts
        .iter()
        .find(|a| match a {
            Action::Cast { choices, .. } => bestow && choices.bestow && target(choices),
            Action::Activate { choices, .. } => !bestow && target(choices),
            _ => false,
        })
        .unwrap_or_else(|| panic!("{name}: {acts:?}"))
        .clone();
    h.submit(A, a).unwrap();
    let remove = |h: &mut Game| {
        h.submit(
            A,
            Action::cast(h.player(A).hand[0], vec![Target::Object(host)]),
        )
        .unwrap();
        settle(h);
    };
    let restored = |h: &Game| {
        let id = find(h, name);
        assert_eq!(h.obj(id).attached_to, None);
        assert_eq!(stats(h, id), stats(g, regular));
        assert!(h.card_view(id).keywords.contains(&k));
    };
    let mut invalid = h.clone();
    remove(&mut invalid);
    restored(&invalid);
    settle(&mut h);
    let attached = find(&h, name);
    assert_eq!(h.obj(attached).attached_to, Some(host));
    assert!(!h
        .characteristics(attached)
        .types
        .has(mtg_engine::card::CardType::Creature));
    assert_eq!(stats(&h, host), (2 + p, 2 + t));
    assert!(h.card_view(host).keywords.contains(&k));
    if !bestow {
        let mut un = h.clone();
        let a = un
            .legal_actions_of_card(A, attached)
            .into_iter()
            .find(|a| matches!(a,Action::Activate{choices,..}if choices.targets.is_empty()))
            .expect("unattach");
        un.submit(A, a).unwrap();
        settle(&mut un);
        restored(&un);
        assert_eq!(stats(&un, host), (2, 2));
        assert!(!un.card_view(host).keywords.contains(&k));
    }
    remove(&mut h);
    restored(&h);
}

fn play(
    g: &mut Game,
    row: &Value,
    source: ObjectId,
    attach: bool,
    frames: &mut Vec<Value>,
    replies: &[Value],
) {
    let name = row["name"].as_str().unwrap();
    let key = row["key"].as_str().unwrap();
    let mut ids = practice::Printings::default();
    ids.set_fixture(source, key);
    let hand = g.obj(source).zone == Zone::Hand;
    let mut sel = Selection::default();
    for tick in 0..3 {
        let menu = practice::menu(g, &sel, false).unwrap();
        let pos=menu.choices.iter().position(|c|match tick{
   0=>c.key==format!("card:{}",source.0+1),
   1=>if attach{matches!(c.answer,Answer::Aim(o,true)if o==source)}else{matches!(c.answer,Answer::Submit(Action::Activate{source:o,..}) if o==source)},
   _=>c.key==format!("card:{}",find(g,"Runeclaw Bear").0+1)
  }).unwrap_or_else(||panic!("{name}: tick={tick} {:?}",menu.choices.iter().map(|c|&c.key).collect::<Vec<_>>()));
        let seq = frames.len() + 1;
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
        let options = menu
            .choices
            .iter()
            .map(|c| {
                let mut opt = json!({"id":c.key,"label":c.label});
                if tick == 2 {
                    if let Some(cid) = c
                        .key
                        .strip_prefix("card:")
                        .and_then(|v| v.parse::<u32>().ok())
                    {
                        opt["card"] = card(
                            g,
                            &ids,
                            &g.card_view_for(ObjectId(cid - 1), A),
                            "Battlefield",
                        );
                    }
                } else if tick == 1 && hand && matches!(c.answer, Answer::Aim(..)) {
                    opt["faceKind"] = json!("alternative")
                }
                opt
            })
            .collect::<Vec<_>>();
        let mut request = json!({"seat":1,"playerSeat":1,"kind":menu.kind,"message":menu.message,"requestId":seq,"options":options});
        if tick > 0 {
            request["sourceCardId"] = json!(source.0 + 1);
            request["sourceCard"] = card(
                g,
                &ids,
                &g.card_view_for(source, A),
                if hand { "Hand" } else { "Battlefield" },
            );
        }
        if tick == 2 {
            request["minCount"] = json!(1);
            request["maxCount"] = json!(1);
            request["abilityKind"] = json!(if hand { "spell" } else { "ability" });
            request["abilityText"] = json!(menu.message);
        }
        view["request"] = request;
        view["awaitingInput"] = json!(true);
        let op = if tick == 2 || (tick == 0 && !hand) {
            "target"
        } else if tick == 0 && hand {
            "cast"
        } else {
            "mode"
        };
        let chosen = &menu.choices[pos];
        frames.push(json!({"seq":seq,"name":name,"result":{"view":view,"index":pos,"key":key,"option":chosen.key,"operation":op}}));
        if let Some(reply) = replies.get(seq - 1) {
            assert_eq!(reply["seq"], seq);
            assert_eq!(reply["name"], name);
            assert_eq!(reply["key"], key);
            assert_eq!(reply["calls"], 1);
            assert_eq!(reply["index"], pos);
            assert_eq!(reply["error"], "");
        }
        match chosen.answer.clone() {
            Answer::Submit(a) => {
                g.submit(A, a).unwrap();
                settle(g);
                return;
            }
            Answer::HandMenu(id) => sel.hand_menu = id,
            Answer::PermanentMenu(id) => sel.permanent = id,
            Answer::Aim(id, alt) => {
                sel = Selection {
                    aiming: Some((id, alt)),
                    ..Default::default()
                }
            }
            _ => panic!("unexpected attachment option"),
        }
    }
    panic!("unresolved attachment")
}
pub(crate) fn activate(_g: Game, row: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    let bestow = match idx(row) {
        10 | 34 | 41 | 56 | 67 | 72 | 4018 | 4024 | 4025 | 4036 | 4100 | 5312 => true,
        15 | 60 | 73 | 4050 => false,
        _ => return,
    };
    let n = row["name"].as_str().unwrap();
    let mut h = game(&mut practice::catalog_db(&[]), n);
    let mut c = h.player(A).hand[0];
    if !bestow {
        h.submit(A, Action::cast(c, vec![])).unwrap();
        settle(&mut h);
        c = find(&h, n);
    }
    play(&mut h, row, c, true, frames, replies);
    let id = find(&h, n);
    assert_eq!(h.obj(id).attached_to, Some(find(&h, "Runeclaw Bear")));
    if !bestow {
        play(&mut h, row, id, false, frames, replies);
        assert_eq!(h.obj(id).attached_to, None);
    }
}
