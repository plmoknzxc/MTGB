//! Real activations, including graveyard, extra-cost, and colored mana paths.
use super::*;
use mtg_engine::{card::Keyword, Zone};
fn key(r: &Value) -> usize {
    r["tap_id"]
        .as_u64()
        .map(|v| v as usize)
        .unwrap_or(usize::MAX)
}
fn name(r: &Value) -> &str {
    r["name"].as_str().unwrap()
}
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .expect(n)
}
fn has(g: &Game, ids: &[ObjectId], n: &str) -> bool {
    ids.iter().any(|&id| g.obj(id).card.name == n)
}
fn pt(g: &Game, id: ObjectId) -> (i32, i32) {
    let v = g.card_view(id);
    (v.power.unwrap(), v.toughness.unwrap())
}

const ALLY: &str = "Elite Vanguard";
const BIG: &str = "Rumbling Baloth";
const AIR: &str = "Storm Crow";
const SMALL: &str = "Fugitive Wizard";
const ART: &str = "Memnite";
fn sub(g: &mut Game, a: Action) {
    let p = g.pending().player().unwrap();
    g.submit(p, a.clone())
        .unwrap_or_else(|e| panic!("bad {a:?} {e:?}"));
}
fn idle(g: &mut Game, i: usize) {
    let p = g.pending().player().unwrap();
    let who = |h: &Game, n: &str| {
        h.battlefield
            .iter()
            .copied()
            .find(|&id| h.obj(id).card.name == n)
    };
    let a = match g.pending() {
        Decision::Priority { .. } => Action::Pass,
        Decision::DeclareAttackers { .. } | Decision::DeclareBlockers { .. } => {
            mtg_engine::scenario::default_answer(g).unwrap().1
        }
        Decision::PickTargets { options, max, .. } => {
            let want = match i {
                8 | 13 | 43 | 87 | 118 => SMALL,
                50 => BIG,
                56 => "Gigantosaurus",
                60 => "Isamaru, Hound of Konda",
                _ => ALLY,
            };
            let desired = if matches!(i, 40 | 71 | 77 | 81 | 90 | 102 | 105 | 110) {
                Target::Player(B)
            } else {
                Target::Object(who(g, want).unwrap_or(ObjectId(0)))
            };
            let mut os = options;
            os.sort_by_key(|t| *t != desired);
            Action::PickTargets {
                targets: os.into_iter().take(max).collect(),
            }
        }
        Decision::PickCards { options, max, .. } => {
            let mut opts = options;
            opts.sort_by_key(|&o| {
                g.obj(o).card.name
                    != match i {
                        58 => "Island",
                        71 => "Memnite",
                        68 => "Forest",
                        _ => ALLY,
                    }
            });
            let n = if i == 71 { 1 } else { max };
            Action::PickCards {
                cards: opts.into_iter().take(n).collect(),
            }
        }
        _ => practice::bot(g, p),
    };
    sub(g, a);
}
fn advance(g: &mut Game, i: usize, goal: impl Fn(&Game) -> bool) {
    for _ in 0..130 {
        if goal(g) {
            return;
        }
        idle(g, i);
    }
    panic!("timeout {:?}", g.pending())
}
fn settle(g: &mut Game, i: usize) {
    advance(g, i, |h| {
        matches!(h.pending(), Decision::Priority { .. }) && h.stack.is_empty()
    })
}
fn main(g: &mut Game, p: PlayerId, i: usize) {
    advance(g, i, |h| {
        h.active == p
            && h.step == Step::Main1
            && h.stack.is_empty()
            && matches!(h.pending(),Decision::Priority{player}if player==p)
    })
}
fn fight(g: &mut Game, i: usize, p: PlayerId, team: &[ObjectId]) {
    advance(g, i, |h| {
        matches!(h.pending(), Decision::DeclareAttackers { .. })
    });
    let other = if p == A { B } else { A };
    sub(
        g,
        Action::DeclareAttackers {
            attackers: team.iter().map(|&id| (id, Target::Player(other))).collect(),
        },
    );
    settle(g, i);
}
pub(super) fn prepare(_g: &mut Game, _r: &Value) {}
pub(super) fn resolved(g: &Game, r: &Value) {
    assert_eq!(g.obj(find(g, name(r))).controller, A)
}
pub(super) fn pick(_g: &Game, _r: &Value, m: &practice::Menu, s: &Selection) -> Option<usize> {
    if s.hand_menu.is_some() {
        return m
            .choices
            .iter()
            .position(|x| matches!(x.answer, Answer::Submit(Action::Cast { .. })));
    }
    None
}
fn start(mut g: Game, r: &Value) -> Game {
    let i = key(r);
    let src = g.player(A).hand[0];
    let mut a = practice::bot(&g, A);
    if matches!(a, Action::PlayLand { .. }) {
        sub(&mut g, a);
        settle(&mut g, i);
        a = practice::bot(&g, A);
    }
    assert!(
        matches!(a,Action::Cast{card,..} if card==src),
        "expected cast {a:?}"
    );
    sub(&mut g, a);
    settle(&mut g, i);
    resolved(&g, r);
    g
}
fn during(g: &mut Game, r: &Value) {
    let i = key(r);
    if !matches!(i, 22 | 24 | 89) {
        main(g, B, i);
        main(g, A, i);
    }
    if i == 34 {
        let src = find(g, name(r));
        if g.obj(src).form.face_down {
            let flip = g
                .legal_actions_of_card(A, src)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            sub(g, flip);
            settle(g, i);
            assert!(!g.obj(src).form.face_down);
        }
    }
    if i == 116 || i == 121 {
        let id = g.player(A).hand[0];
        let ts = if i == 121 {
            vec![Target::Object(find(g, SMALL))]
        } else {
            vec![]
        };
        sub(g, Action::cast(id, ts));
        settle(g, i);
    }
    if i == 3 {
        fight(g, i, A, &[find(g, ALLY)]);
    }
}
fn area(i: usize) -> Zone {
    match i {
        9 | 32 | 37 | 41 | 42 | 85 | 93 => Zone::Hand,
        1 | 33 | 36 | 49 | 55 | 62 | 81 | 96 => Zone::Graveyard,
        _ => Zone::Battlefield,
    }
}
fn act(g: &Game, r: &Value, zone: Zone, index: usize) -> Action {
    let n = name(r);
    let i = key(r);
    let id = match zone {
        Zone::Hand => g.player(A).hand[0],
        Zone::Graveyard => *g
            .player(A)
            .graveyard
            .iter()
            .find(|&&x| g.obj(x).card.name == n)
            .unwrap(),
        _ => find(g, n),
    };
    if matches!(i, 15 | 19 | 67 | 83 | 103) {
        return g.legal_mana_actions(A, &|o| o == id).remove(0);
    }
    let actions = g.legal_actions_of_card(A, id);
    let targets: Vec<Target> = match i {
        0 | 23 | 46 | 107 => vec![Target::Object(find(g, ALLY))],
        9 | 25 | 31 | 42 | 44 | 108 if index == 0 => vec![Target::Object(find(g, BIG))],
        17 | 34 | 63 | 70 | 77 | 86 | 111 | 116 => vec![Target::Player(B)],
        45 => vec![Target::Object(find(g, AIR))],
        66 => vec![Target::Object(id)],
        _ => vec![],
    };
    let mut legal = actions
        .iter()
        .filter(|a| matches!(a,Action::Activate{index:j,..}if *j==index))
        .cloned()
        .collect::<Vec<_>>();
    legal.sort_by_key(|a| {
        if let Action::Activate { choices, .. } = a {
            let ts = choices
                .targets
                .iter()
                .flatten()
                .copied()
                .collect::<Vec<_>>();
            (
                i != 32 && ts != targets,
                if i == 25 {
                    choices.x.abs_diff(2)
                } else if i == 32 {
                    2 - ts.len() as u32
                } else {
                    0
                },
            )
        } else {
            (false, 0)
        }
    });
    let a = legal
        .first()
        .unwrap_or_else(|| panic!("no activation {id:?} {:?}", actions.first()))
        .clone();

    a
}
fn hits(i: usize) -> bool {
    matches!(i,2|4..=8|10..=13|16|20|21|27|30|38|40|43|48|50|51|54|56|59|60|65|69|71|73|76|79..=81|84|87|90|92|95|97|99..=102|105|106|109|110|112|117|118|122)
}
fn duel(g: &mut Game, r: &Value) {
    let i = key(r);
    let src = find(g, name(r));
    if i == 101 {
        main(g, B, i);
        fight(
            g,
            i,
            B,
            &[find(g, BIG), find(g, SMALL), find(g, "Ornithopter")],
        );
        return;
    }
    if matches!(i, 50 | 80 | 117) {
        let id = g.player(A).hand[0];
        let target = if i == 117 { find(g, ALLY) } else { src };
        let ts = if i == 80 {
            vec![]
        } else {
            vec![Target::Object(target)]
        };
        sub(g, Action::cast(id, ts));
        settle(g, i);
    }
    let mut team = vec![src];
    if matches!(
        i,
        2 | 4 | 5 | 7 | 12 | 20 | 21 | 59 | 69 | 76 | 79 | 81 | 97 | 100 | 109 | 112 | 117
    ) {
        team.push(find(g, ALLY));
    }
    if i == 95 {
        team.push(find(g, AIR))
    }
    fight(g, i, A, &team);
}
pub(super) fn check(g: Game, r: &Value) {
    let i = key(r);
    let mut h = start(g.clone(), r);
    during(&mut h, r);
    if matches!(i, 9 | 44) {
        let k = if i == 9 { 2 } else { 1 };
        assert_eq!(h.player(B).hand.len() + k, g.player(B).hand.len() + 1);
        assert_eq!(h.player(B).graveyard.len(), g.player(B).graveyard.len() + k);
    }
    if i == 97 {
        let mut f = h.clone();
        main(&mut f, B, i);
        let flying = find(&f, "Ornithopter");
        let ground = find(&f, BIG);
        fight(&mut f, i, B, &[flying, ground]);
        assert!(!f.battlefield.contains(&flying));
        assert!(has(&f, &f.player(B).graveyard, "Ornithopter"));
        assert_eq!(f.obj(ground).damage, 0);
    }
    if matches!(i, 34 | 114) {
        let mut f = g.clone();
        let x = f.player(A).hand[0];
        let sel = Selection {
            hand_menu: Some(x),
            ..Default::default()
        };
        let menu = practice::menu(&f, &sel, false).unwrap();
        let a = menu
            .choices
            .iter()
            .find_map(|c| match &c.answer {
                Answer::Submit(a @ Action::Activate { .. }) if i == 114 => Some(a.clone()),
                Answer::Submit(a @ Action::Cast { choices, .. })
                    if i == 34 && choices.face_down =>
                {
                    Some(a.clone())
                }
                _ => None,
            })
            .expect("absent alternate ability");
        sub(&mut f, a);
        settle(&mut f, i);
        if i == 34 {
            let src = *f.battlefield.last().unwrap();
            assert!(f.obj(src).form.face_down);
            assert_eq!(pt(&f, src), (2, 2));
            assert!(!f.card_view(src).keywords.contains(&Keyword::Flying));
            main(&mut f, B, i);
            main(&mut f, A, i);
            let un = f
                .legal_actions_of_card(A, src)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            let menu = practice::menu(&f, &Selection::default(), false).unwrap();
            let choice = menu
                .choices
                .iter()
                .find(|c| c.key == format!("card:{}", src.0 + 1))
                .expect("flip not offered");
            assert!(
                matches!(&choice.answer,Answer::Submit(a) if a==&un),
                "flip did not submit"
            );
            sub(&mut f, un);
            settle(&mut f, i);
            assert!(!f.obj(src).form.face_down);
            assert!(f.card_view(src).keywords.contains(&Keyword::Flying));
        } else {
            for n in (1..=4).rev() {
                let exile = *f.player(A).exile.last().unwrap();
                assert_eq!(f.obj(exile).card.name, name(r));
                assert_eq!(f.obj(exile).counters.values().sum::<i32>(), n);
                main(&mut f, B, i);
                for _ in 0..120 {
                    if f.active == A
                        && f.step == Step::Main1
                        && matches!(f.pending(), Decision::Priority { .. })
                    {
                        break;
                    }
                    if n == 1 && matches!(f.pending(),Decision::Priority{player}if player==A) {
                        let acts = f.legal_actions_of_card(A, exile);
                        if let Some(a) = acts.into_iter().find(|a| matches!(a, Action::Cast { .. }))
                        {
                            let menu = practice::menu(&f, &Selection::default(), false).unwrap();
                            assert_eq!(menu.kind, "InputConfirm");
                            assert!(menu.message.contains("延缓"));
                            assert_eq!(menu.choices.len(), 2);
                            assert!(menu.choices.iter().any(|c| c.key == "no"
                                && matches!(c.answer, Answer::Submit(Action::Pass))));
                            let choice = menu
                                .choices
                                .iter()
                                .find(|c| c.key == "yes")
                                .expect("suspend cast absent from confirmation");
                            assert!(
                                matches!(&choice.answer,Answer::Submit(v) if v==&a),
                                "suspend did not submit"
                            );
                            sub(&mut f, a);
                            settle(&mut f, i);
                            continue;
                        }
                    }
                    idle(&mut f, i);
                }
            }
            let id = find(&f, name(r));
            assert!(f.card_view(id).keywords.contains(&Keyword::Haste));
        }
    }
    if i == 68 {
        let mut db = practice::catalog_db(&[]);
        let fixture=serde_json::from_value(json!({"name":"offering","players":[{"battlefield":["Island","Forest","Forest","Forest","Moonfolk Puzzlemaker","Futurist Spellthief","Runeclaw Bear"],"hand":[name(r)]},{"library":["Forest"]}],"start":{"turn":3,"active":1,"phase":"main1"}})).unwrap();
        let mut f = mtg_engine::scenario::build(&mut db, &fixture).unwrap();
        advance(
            &mut f,
            i,
            |h| matches!(h.pending(),Decision::Priority{player}if player==A),
        );
        let x = f.player(A).hand[0];
        let acts = f.legal_actions_of_card(A, x);
        assert_eq!(acts.len(), 2);
        let menu = practice::menu(&f, &Selection::default(), false).unwrap();
        assert!(menu
            .choices
            .iter()
            .any(|c| matches!(c.answer,Answer::HandMenu(Some(o))if o==x)));
        let menu = practice::menu(
            &f,
            &Selection {
                hand_menu: Some(x),
                ..Default::default()
            },
            false,
        )
        .unwrap();
        assert!(menu
            .choices
            .iter()
            .any(|c| matches!(c.answer,Answer::Aim(o,true)if o==x)));
        let pay = practice::menu(
            &f,
            &Selection {
                aiming: Some((x, true)),
                ..Default::default()
            },
            false,
        )
        .unwrap();
        for n in ["Moonfolk Puzzlemaker", "Futurist Spellthief"] {
            let cost = find(&f, n);
            let mut trial = f.clone();
            let action = pay
                .choices
                .iter()
                .find_map(|c| match &c.answer {
                    Answer::Submit(a @ Action::Cast { choices, .. })
                        if choices.sacrifice == [cost] =>
                    {
                        Some(a.clone())
                    }
                    _ => None,
                })
                .expect("sacrifice not selectable");
            sub(&mut trial, action);
            assert!(has(&trial, &trial.player(A).graveyard, n));
            assert!(trial.battlefield.contains(&find(&f, "Runeclaw Bear")));
            assert_eq!(
                trial
                    .battlefield
                    .iter()
                    .filter(|&&o| trial.obj(o).tapped)
                    .count(),
                4
            );
            settle(&mut trial, i);
            find(&trial, name(r));
        }
        assert!(!pay
            .choices
            .iter()
            .any(|c| c.key == format!("card:{}", find(&f, "Runeclaw Bear").0 + 1)));
    }

    if i == 14 {
        assert!(has(&h, &h.player(A).hand, name(r)))
    }
    if i == 78 {
        let mut f = h.clone();
        let x = f.player(A).hand[0];
        sub(&mut f, Action::cast(x, vec![]));
        settle(&mut f, i);
        assert_eq!(tokens(&f, "Thopter"), 1);
    }
    if i == 104 {
        let mut f = h.clone();
        main(&mut f, B, i);
        let src = find(&f, name(r));
        let spell = *f
            .player(B)
            .hand
            .iter()
            .find(|&&x| f.obj(x).card.name == "Giant Growth")
            .unwrap();
        sub(&mut f, Action::cast(spell, vec![Target::Object(src)]));
        settle(&mut f, i);
        assert_eq!(tokens(&f, "Warrior"), 1);
    }
    if i == 79 {
        let mut f = h.clone();
        let mut db = practice::catalog_db(&[]);
        let energy = mtg_engine::card::CounterKind::Named("ENERGY".into());
        let dead = *f.player(A).graveyard.last().unwrap();
        for _ in 0..4 {
            assert!(!f
                .legal_actions_of_card(A, dead)
                .iter()
                .any(|a| matches!(a, Action::Activate { .. })));
            let spell = f.create_card(A, db.get("Tune the Narrative").unwrap(), Zone::Hand);
            sub(&mut f, Action::cast(spell, vec![]));
            settle(&mut f, i);
        }
        assert_eq!(f.player_counter(A, &energy), 8);
        let a = act(&f, r, Zone::Graveyard, 0);
        sub(&mut f, a);
        settle(&mut f, i);
        assert_eq!(f.player_counter(A, &energy), 0);
        assert!(f
            .battlefield
            .iter()
            .any(|&o| f.obj(o).moved_from == Some(dead)));
        main(&mut f, B, i);
        assert!(has(&f, &f.player(A).exile, name(r)));
    }
    if hits(i) {
        let mut fork = h.clone();
        duel(&mut fork, r);
        verify_hit(&mut fork, &h, r);
        if i != 81 {
            return;
        }
    }
    let zone = area(i);
    let mut t = if zone == Zone::Hand { g } else { h };
    if i == 37 || i == 85 {
        let x = find(&t, ALLY);
        fight(&mut t, i, A, &[x])
    }
    let a = act(&t, r, zone, 0);
    let b = t.clone();
    sub(&mut t, a);
    settle(&mut t, i);
    verify_act(&mut t, &b, r, zone);
    if matches!(i, 31 | 53) {
        let a = act(&t, r, zone, 1);
        sub(&mut t, a);
        settle(&mut t, i);
        let id = find(&t, name(r));
        if i == 31 {
            assert!(!t.obj(id).tapped)
        } else {
            assert_eq!(t.obj(id).regen_shields, 1)
        }
    }
    if i == 91 {
        let mut f = b.clone();
        let a = act(&f, r, Zone::Graveyard, 1);
        sub(&mut f, a);
        settle(&mut f, i);
        assert!(has(&f, &f.player(A).exile, name(r)));
        assert_eq!(tokens(&f, "Beast"), 1);
    }
}

fn select(
    g: &Game,
    r: &Value,
    zone: Zone,
    j: usize,
    frames: &mut Vec<Value>,
    replies: &[Value],
) -> Action {
    replay(g, r, zone, act(g, r, zone, j), frames, replies)
}

/// Replays one concrete legal action through the same client menu and callback path.
pub(crate) fn replay(
    g: &Game,
    r: &Value,
    zone: Zone,
    action: Action,
    frames: &mut Vec<Value>,
    replies: &[Value],
) -> Action {
    let k = key(r);
    let n = name(r);
    let j = match &action {
        Action::Activate { index, .. } | Action::ActivateMana { index, .. } => *index,
        _ => unreachable!(),
    };
    let (id, target, tap) = match &action {
        Action::Activate {
            source, choices, ..
        } => (
            *source,
            choices
                .targets
                .iter()
                .flatten()
                .copied()
                .chain(
                    choices
                        .sacrifice
                        .iter()
                        .chain(&choices.discard)
                        .chain(choices.cost_picks.iter().flatten().filter(|_| choices.counter_takes.is_empty()))
                        .chain(choices.counter_takes.iter().flat_map(|t| std::iter::repeat(&t.card).take(t.n as usize)))
                        .copied()
                        .map(Target::Object),
                )
                .collect::<Vec<_>>(),
            false,
        ),
        Action::ActivateMana { source, .. } => (*source, vec![], true),
        _ => unreachable!(),
    };
    let mut sel = Selection::default();
    // Each cost selection takes a separate callback. Lathril alone taps ten Elves.
    let extra = if r["active_case"].is_number() {
        match &action {
            Action::Activate { choices, .. } => choices.tap.len() + target.len(),
            _ => 0,
        }
    } else {
        0
    };
    for tick in 0..10 + extra {
        let m = practice::menu(g, &sel, false).unwrap();
        let pos = m
            .choices
            .iter()
            .position(|c| {
                if tick == 0 {
                    c.key == format!("card:{}", id.0 + 1)
                } else {
                    match &c.answer {
                        Answer::AimLoyalty(s, index) => !tap && *s == id && *index == j,
                        Answer::Pay(Action::Activate{source,index,..}) => !tap && *source==id && *index==j,
                        Answer::ChooseAmount(Action::Activate{source,index,choices:amount,..}) => {
                            !tap && *source==id && *index==j && matches!(&action,Action::Activate{choices,..}
                                if amount.x==choices.x && amount.targets.iter().flatten().count()==choices.targets.iter().flatten().count())
                        }
                        Answer::Toggle(c) => matches!(&action,Action::Activate{choices,..} if choices.tap.get(sel.cards.len())==Some(c)),
                        Answer::PickNewTarget(t) => target.get(sel.new_targets.len()) == Some(t),
                        Answer::Submit(a) => *a == action,
                        _ => false,
                    }
                }
            })
            .unwrap_or_else(|| {
                panic!(
                    "{k} {j} mana={tap} tick {tick} expect {target:?}, menu {:?}",
                    m.choices.iter().map(|c| &c.key).collect::<Vec<_>>()
                )
            });
        {
            let seq = frames.len() + 1;
            let key = r["key"].as_str().unwrap();
            let mut ids = practice::Printings::default();
            ids.set_fixture(id, key);
            // This fixture begins after entry resolution. Reconstruct the token
            // identities normally saved by the production TokenCreated handler.
            let creator = match n {
                "Gilded Assault Cart" | "Capenna Express" => "Skullport Merchant",
                "Halsin, Emerald Archdruid" | "Tangle Tumbler" | "Ellyn Harbreeze, Busybody" | "Raff, Weatherlight Stalwart" => "Raise the Alarm",
                "Idol of Oblivion" | "Selesnya Eulogist" | "Combine Chrysalis" => "Raise the Alarm",
                _ => n,
            };
            let keys = mtgb_sa::entry_keys(creator);
            for &t in g.battlefield.iter().filter(|&&o| g.obj(o).token) {
                if g.obj(t).card.name == creator && matches!(n,"Osgood, Operation Double"|"Skyclave Relic") {
                    ids.record_copy(g, id, t);
                    continue;
                }
                let spec = mtgb_sa::token_specs()
                    .find(|s| {
                        (keys.contains(&s.key) || practice::printing(creator).token.is_some_and(|spec|spec.key==s.key))
                            && s.script
                                .lines()
                                .next()
                                .and_then(|l| l.strip_prefix("Name:"))
                                == Some(g.obj(t).card.name.as_str())
                    })
                    .expect("activation token must match the source template");
                let origin = if creator==n { id } else {
                    *g.battlefield.iter().chain(g.player(A).graveyard.iter()).find(|&&o|g.obj(o).card.name==creator).expect(creator)
                };
                ids.tokens.insert(t, (ids.key(g, origin), spec));
            }
            let mem = LibraryMemory::default();
            let mut view = views(g, &ids, &mem, "Constructed", 1, true, &sel).remove(0);
            let opt = &m.choices[pos].key;
            let options = m
                .choices
                .iter()
                .map(|c| {
                    let mut v = json!({"id":c.key,"label":c.label});
                    if matches!(m.kind, "InputSelectTargets"|"InputSelectCardsFromList") {
                        if let Some(cid) = c
                            .key
                            .strip_prefix("card:")
                            .and_then(|z| z.parse::<u32>().ok())
                        {
                            let oid = ObjectId(cid - 1);
                            v["card"] = card(
                                g,
                                &ids,
                                &g.card_view_for(oid, A),
                                match g.obj(oid).zone {
                                    Zone::Graveyard => "Graveyard",
                        Zone::Exile => "Exile",
                                    Zone::Hand => "Hand",
                                    _ => "Battlefield",
                                },
                            );
                        }
                    }
                    v
                })
                .collect::<Vec<_>>();
            let op = if m.kind == "dialog" { "mode" } else { "target" };
            let mut req = json!({"seat":1,"playerSeat":1,"kind":m.kind,"message":m.message,"options":options,"requestId":seq});
            if tick > 0 {
                req["sourceCardId"] = json!(id.0 + 1);
                req["sourceCard"] = card(
                    g,
                    &ids,
                    &g.card_view_for(id, A),
                    match zone {
                        Zone::Hand => "Hand",
                        Zone::Graveyard => "Graveyard",
                        Zone::Exile => "Exile",
                        _ => "Battlefield",
                    },
                );
            }
            if m.kind == "InputSelectTargets" {
                req["abilityKind"] = json!("ability");
                req["abilityText"] = json!(m.message);
                req["minCount"] = json!(1);
                req["maxCount"] = json!(1);
                if r["lane"]=="active" && practice::printing(n).chain.is_some_and(|c|matches!(c.target,"active199"|"active200"|"active201"|"active202")){
                    let min=usize::from(!m.choices.iter().any(|c|c.key=="ok"));
                    req["minCount"]=min.into();
                    req["remainingCount"]=min.into();
                }
                if n=="Copper-Leaf Angel"{
                    super::super::sacrifice_land_bounds(&mut req,&m,&sel);
                }
            } else if m.kind == "InputSelectCardsFromList" {
                req["minCount"] = 0.into();
                req["maxCount"] = m.tap_limit.unwrap().into();
                req["remainingCount"] = 0.into();
            }
            view["request"] = req;
            view["awaitingInput"] = json!(true);
            frames.push(json!({"seq":seq,"name":n,"result":{"view":view,"index":pos,"key":key,"option":opt,"operation":op}}));
            if let Some(v) = replies.get(seq - 1) {
                assert_eq!(v["name"], n);
                assert_eq!(v["seq"], seq);
                assert_eq!(v["key"], key);
                assert_eq!(v["error"], "");
                assert_eq!(v["calls"], 1);
                assert_eq!(v["index"], pos);
            }
        }
        match m.choices[pos].answer.clone() {
            Answer::Submit(a) => {
                assert!(
                    matches!(a,Action::Activate{source,index,..}if source==id && j==index && !tap)
                        || matches!(a,Action::ActivateMana{source,index,..}if source==id && tap && index==j),
                    "{k} {j} {tap} {a:?}"
                );
                return a;
            }
            Answer::HandMenu(s) => sel.hand_menu = s,
            Answer::PermanentMenu(s) => sel.permanent = s,
            Answer::Pay(a) => sel=Selection{payment:Some(a),..Default::default()},
            Answer::ChooseAmount(a) => sel=Selection{variable:Some(a),..Default::default()},
            Answer::Toggle(c) => sel.cards.push(c),
            Answer::AimLoyalty(id, index) => {
                sel = Selection {
                    aiming: Some((id, false)),
                    loyalty_index: Some(index),
                    ..Default::default()
                }
            }
            Answer::PickNewTarget(t) => sel.new_targets.push(t),
            _ => panic!("unhandled answer for {n}"),
        }
    }
    panic!("cycle")
}

pub(super) fn activate(g: Game, r: &Value, f: &mut Vec<Value>, rp: &[Value]) {
    let i = key(r);
    if hits(i) && i != 81 {
        return;
    }
    let zone = area(i);
    let mut t = if zone == Zone::Hand {
        g
    } else {
        let mut h = start(g, r);
        during(&mut h, r);
        h
    };
    if i == 37 || i == 85 {
        let x = find(&t, ALLY);
        fight(&mut t, i, A, &[x])
    }
    let mut grave = t.clone();
    let a = select(&t, r, zone, 0, f, rp);
    sub(&mut t, a);
    settle(&mut t, i);
    if matches!(i, 31 | 53) {
        let a = select(&t, r, zone, 1, f, rp);
        sub(&mut t, a);
        settle(&mut t, i)
    }
    if i == 91 {
        let a = select(&grave, r, Zone::Graveyard, 1, f, rp);
        sub(&mut grave, a);
        settle(&mut grave, i)
    }
}
fn plus(g: &Game, id: ObjectId) -> i32 {
    *g.obj(id)
        .counters
        .get(&mtg_engine::card::CounterKind::P1P1)
        .unwrap_or(&0)
}
fn tokens(g: &Game, s: &str) -> usize {
    g.battlefield
        .iter()
        .filter(|&&o| {
            g.obj(o).token && g.obj(o).controller == A && g.characteristics(o).types.has_subtype(s)
        })
        .count()
}
fn verify_hit(g: &mut Game, b: &Game, r: &Value) {
    let i = key(r);
    let id = find(b, name(r));
    let other = find(b, ALLY);
    let big = find(b, BIG);
    let small = find(b, SMALL);
    let air = find(b, AIR);
    let a = g.player(A);
    let z = g.player(B);
    let own = b.player(A);
    let opp = b.player(B);
    let delta = |o, p, t| {
        let (x, y) = pt(b, o);
        assert_eq!(pt(g, o), (x + p, y + t), "{i}")
    };
    let kw = |o, k| {
        assert!(
            g.card_view(o).keywords.contains(&k),
            "{i} {k:?} {:?}",
            g.card_view(o).keywords
        )
    };
    match i {
        2 | 7 | 20 | 69 | 76 | 109 => kw(other, Keyword::Flying),
        4 => assert_eq!(a.life, own.life + 2),
        5 => {
            kw(id, Keyword::Indestructible);
            kw(other, Keyword::Indestructible)
        }
        6 => {
            kw(id, Keyword::Deathtouch);
            kw(other, Keyword::FirstStrike)
        }
        8 => {
            assert!(g.cant_block(small));
            assert!(g.cant_block(big));
        }
        10 => delta(id, 1, 0),
        11 => kw(id, Keyword::DoubleStrike),
        12 => {
            assert!(!g.obj(other).tapped);
            advance(g, i, |h| {
                matches!(h.pending(), Decision::DeclareAttackers { .. })
            });
            assert_eq!(g.active, A);
            assert_eq!(g.turn, b.turn);
        }
        13 => {
            assert_eq!(plus(g, id), 1);
            assert!(has(g, &z.exile, SMALL))
        }
        16 => {
            kw(id, Keyword::Lifelink);
            delta(id, 1, 1)
        }
        21 | 59 => assert!(!g.obj(other).tapped),
        27 => assert!(g.battlefield.iter().any(|&x| plus(g, x) == 2)),
        30 => {
            assert_eq!(a.graveyard.len() + 1, own.graveyard.len());
            assert!(g
                .battlefield
                .iter()
                .any(|&x| g.obj(x).moved_from == Some(own.graveyard[1])))
        }
        38 => assert_eq!(z.hand.len(), opp.hand.len() + 1),
        40 => {
            assert_eq!(g.obj(big).damage, 1);
            assert!(!g.battlefield.contains(&small));
        }
        43 => assert!(!g.battlefield.contains(&small)),
        48 => {
            assert!(a.hand.len() == own.hand.len() + 1 && has(g, &a.hand, "Atarka, World Render"))
        }
        50 => assert!(has(g, &z.exile, BIG)),
        51 => assert_eq!(a.life, own.life + 1),
        54 => assert_eq!(tokens(g, "Devil"), 1),
        56 => kw(find(g, "Gigantosaurus"), Keyword::Flying),
        60 => kw(find(g, "Isamaru, Hound of Konda"), Keyword::Deathtouch),
        65 => assert_eq!(tokens(g, "Treasure"), 1),
        71 => {
            assert_eq!(plus(g, id), 2);
            assert_eq!(z.life, opp.life - 2)
        }
        73 => {
            kw(id, Keyword::DoubleStrike);
            assert_eq!(a.graveyard.len(), own.graveyard.len() + 1)
        }
        79 => {
            delta(other, 2, 2);
            kw(other, Keyword::Indestructible)
        }
        80 => {
            kw(id, Keyword::FirstStrike);
            delta(id, 2, 0)
        }
        81 => assert_eq!(z.graveyard.len(), opp.graveyard.len() + 2),
        84 => {
            assert_eq!(a.life, own.life - 1);
            assert!(plus(g, id) == 1 || tokens(g, "Spirit") == 1)
        }
        87 => assert!(has(g, &z.hand, SMALL)),
        90 => {
            assert_eq!(tokens(g, "Treasure"), 1);
            assert_eq!(z.life, opp.life - 1)
        }
        92 => {
            let src = own.graveyard[2];
            let action = g
                .legal_actions_of_card(A, src)
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..}if choices.flashback))
                .expect("flashback");
            sub(g, action);
            settle(g, i);
            assert!(has(g, &g.player(A).exile, "Shock"));
        }
        95 => delta(air, 2, 2),
        97 => {
            kw(other, Keyword::Flying);
            delta(other, pt(g, id).0, 0)
        }
        99 => {
            assert_eq!(a.graveyard.len(), own.graveyard.len() + 2);
            assert_eq!(a.hand.len(), own.hand.len() + 1);
            assert!(has(g, &a.hand, "Memnite"));
        }
        100 => {
            assert_eq!(pt(g, other), (4, 4));
            kw(other, Keyword::Indestructible);
            assert!(!g.obj(other).tapped)
        }
        101 => assert!(plus(g, id) >= 3),
        102 => {
            assert!(has(g, &a.exile, "Shock"));
            assert_eq!(z.life, opp.life - 2)
        }
        105 => assert_eq!(z.life, opp.life - 1),
        106 => {
            assert_eq!(plus(g, other), 1);
            assert_eq!(z.life, opp.life - 1)
        }
        110 => {
            assert_eq!(z.life, opp.life - 2);
            assert!(has(g, &a.graveyard, "Shock"))
        }
        112 => {
            kw(other, Keyword::Flying);
            kw(other, Keyword::Lifelink)
        }
        117 => kw(other, Keyword::DoubleStrike),
        118 => assert_eq!(pt(g, small), (0, 1)),
        122 => assert!(has(g, &g.battlefield, "Fervor")),
        _ => panic!("uncovered attack {i}"),
    }
}
fn verify_act(g: &mut Game, b: &Game, r: &Value, zone: Zone) {
    let i = key(r);
    let id = if zone == Zone::Hand {
        b.player(A).hand[0]
    } else {
        find(b, name(r))
    };
    let other = find(b, ALLY);
    let big = find(b, BIG);
    let air = find(b, AIR);
    let a = g.player(A);
    let z = g.player(B);
    let own = b.player(A);
    let opp = b.player(B);
    let delta = |o, p, t| {
        let (x, y) = pt(b, o);
        assert_eq!(pt(g, o), (x + p, y + t), "{i}")
    };
    let kw = |o, k| assert!(g.card_view(o).keywords.contains(&k), "{i} {k:?}");
    let gone = || assert!(!g.battlefield.contains(&id));
    let mana = |n| {
        assert_eq!(
            a.pool
                .units()
                .iter()
                .filter(|u| u.source == Some(id))
                .count(),
            n
        )
    };
    match i {
        0 => {
            assert!(has(g, &a.exile, ALLY));
            main(g, B, i);
            assert_ne!(find(g, ALLY), other)
        }
        1 | 36 | 96 => {
            assert!(g
                .battlefield
                .iter()
                .any(|&o| o != id && g.obj(o).card.name == name(r) && g.obj(o).tapped));
            assert_eq!(a.hand.len() + if i == 36 { 3 } else { 2 }, own.hand.len())
        }
        3 => kw(other, Keyword::FirstStrike),
        9 => assert!(has(g, &z.graveyard, BIG)),
        14 | 24 | 72 | 114 => delta(id, 1, 0),
        15 | 67 => mana(2),
        19 => {
            mana(1);
            assert_eq!(a.hand.len(), 2)
        }
        17 => {
            gone();
            assert_eq!((a.life, z.life), (own.life + 4, opp.life - 4))
        }
        18 => delta(id, 1, 1),
        22 => {
            kw(id, Keyword::Shroud);
            assert!(g.obj(id).tapped);
            let size = a.library.len();
            main(g, B, i);
            main(g, A, i);
            assert!(g.battlefield.contains(&id) && g.obj(id).tapped);
            assert_eq!(g.player(A).library.len() + 3, size)
        }
        23 => {
            assert_ne!(find(g, ALLY), other);
            assert_eq!(a.life, own.life + 1)
        }
        25 => {
            delta(id, 2, 0);
            delta(big, 0, -2)
        }
        26 => {
            assert_eq!(plus(g, id), 2);
            assert_eq!(a.graveyard.len(), own.graveyard.len() + 1)
        }
        28 => {
            delta(id, 2, 0);
            assert_eq!(a.life, 38)
        }
        29 | 82 | 88 | 98 | 120 => {
            gone();
            assert!(has(g, &a.hand, name(r)));
            if i == 82 {
                assert_eq!(a.life, own.life - 2)
            }
            if i == 120 {
                assert_eq!(a.life, own.life - 1)
            }
        }
        31 => {
            assert!(g.obj(id).tapped);
            assert!(has(g, &z.graveyard, BIG))
        }
        32 => assert_eq!(a.exile.len() + z.exile.len(), 2),
        33 | 49 | 55 => assert!(has(g, &a.hand, name(r))),
        34 => assert_eq!(z.life, opp.life - 1),
        35 => {
            assert_eq!(plus(g, id), 1);
            assert!(g
                .battlefield
                .iter()
                .any(|&x| g.obj(x).moved_from == Some(own.graveyard[1]) && g.obj(x).tapped))
        }
        37 | 85 => {
            let n = if i == 37 { 4 } else { 9 };
            delta(other, n, n);
            kw(other, Keyword::Trample)
        }
        39 => {
            assert_eq!(tokens(g, "Beast"), 1);
            assert!(g
                .battlefield
                .iter()
                .any(|&x| g.obj(x).token && pt(g, x) == (8, 8)))
        }
        41 => {
            assert_eq!(a.library.len() + 1, own.library.len());
            assert!(g
                .battlefield
                .iter()
                .any(|&x| !b.battlefield.contains(&x) && g.obj(x).tapped))
        }
        42 | 44 => delta(big, -2, -2),
        45 => assert_eq!(plus(g, air), 1),
        46 => {
            delta(id, 1, 1);
            assert_eq!(plus(g, other), 1)
        }
        47 => {
            gone();
            assert_eq!(a.hand.len(), own.hand.len());
            assert_eq!(a.graveyard.len(), own.graveyard.len() + 2)
        }
        52 => {
            delta(id, 1, 1);
            assert!(g
                .battlefield
                .iter()
                .any(|&x| !b.obj(x).tapped && g.obj(x).tapped))
        }
        53 => {
            assert_eq!(plus(g, id), 1);
            assert!(a.hand.is_empty())
        }
        57 | 61 | 115 => {
            assert_eq!(g.obj(id).regen_shields, 1);
            if i != 115 {
                assert_eq!(a.life, own.life - if i == 57 { 4 } else { 1 })
            }
        }
        58 => {
            assert_eq!(tokens(g, "Treasure"), 1);
            assert_eq!(a.graveyard.len(), own.graveyard.len() + 1)
        }
        62 => {
            assert!(has(g, &a.exile, name(r)));
            assert_eq!(tokens(g, "Spirit"), 2)
        }
        63 => {
            assert_eq!(z.life, opp.life - 1);
            assert_eq!(a.hand.len(), own.hand.len() + 1)
        }
        64 => {
            gone();
            assert!(has(g, &a.exile, name(r)));
            assert_eq!(a.hand.len(), own.hand.len() + 1)
        }
        66 => kw(id, Keyword::Haste),
        68 => {
            assert!(a.hand.len() < own.hand.len());
            assert_eq!(
                g.battlefield.len() - b.battlefield.len(),
                own.hand.len() - a.hand.len()
            );
        }
        70 => {
            gone();
            assert!(has(g, &z.graveyard, "Runeclaw Bear"))
        }
        74 => {
            assert_eq!(a.life, own.life - 2);
            assert_eq!(a.hand.len(), own.hand.len() + 1)
        }
        75 => delta(id, 2, 1),
        77 => {
            assert_eq!(plus(g, id), 1);
            assert_eq!(z.life, opp.life - 2);
            assert!(has(g, &a.exile, ART))
        }
        78 => {
            assert_eq!(a.hand.len(), own.hand.len() + 1);
            assert_eq!(a.graveyard.len(), own.graveyard.len() + 2)
        }
        81 => assert_eq!(g.obj(a.library[a.library.len() - 2]).card.name, name(r)),
        83 => {
            mana(1);
            assert_eq!(a.graveyard.len(), own.graveyard.len() + 2)
        }
        86 => {
            assert_eq!(a.hand.len(), own.hand.len() + 1);
            assert_eq!(z.hand.len(), opp.hand.len() + 1)
        }
        89 => {
            assert!(g.obj(id).tapped);
            assert_eq!(g.obj(id).counters.values().sum::<i32>(), 2)
        }
        91 => assert_eq!(tokens(g, "Beast"), 1),
        93 => {
            assert_eq!(a.life, own.life + 3);
            assert!(has(g, &a.hand, "Forest"))
        }
        94 => {
            delta(air, 1, 0);
            assert_eq!(pt(g, air).1, 3)
        }
        103 => mana(3),
        104 => delta(id, 4, 4),
        107 => kw(other, Keyword::Flying),
        108 => {
            assert!(has(g, &z.hand, BIG));
            assert!(g.obj(id).tapped)
        }
        111 => assert_eq!(z.life, opp.life - 2),
        113 => {
            gone();
            assert_eq!(tokens(g, "Insect"), 2)
        }
        116 => {
            gone();
            assert_eq!(plus(b, id), 1);
            assert_eq!(z.life, opp.life - 1)
        }
        119 => {
            delta(id, 1, 1);
            assert!(g
                .battlefield
                .iter()
                .any(|&x| !b.battlefield.contains(&x) && g.obj(x).tapped))
        }
        121 => {
            assert_eq!(plus(g, id), 1);
            kw(id, Keyword::Indestructible)
        }
        _ => panic!("uncovered activation {i}"),
    }
}
