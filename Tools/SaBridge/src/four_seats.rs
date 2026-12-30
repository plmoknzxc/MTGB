//! Two- and four-seat bridge probes. Keep runtime paths separate from rules assertions.
use crate::practice::{self, Selection};
use mtg_engine::mana::{Mana, ManaVia};
use mtg_engine::seat::CommanderRules;
use mtg_engine::{Action, CardDb, Decision, Game, ObjectId, PlayerId, Target};
use serde_json::{json, Value};
use std::io::Write;

#[path = "hand_extra.rs"]
mod hand_extra;
#[path = "hand_fixtures.rs"]
mod hand_fixtures;
#[path = "random_cast.rs"]
mod random_cast;

// Seat 3 exposes code that assumes a duel or always picks the next seat.
const C: PlayerId = PlayerId(2);

fn table(db: &mut CardDb, players: Value) -> Game {
    let spec = serde_json::from_value(json!({"name":"four","players":players,
   "start":{"turn":5,"active":2,"phase":"main1"}}))
    .unwrap();
    let mut g = mtg_engine::scenario::build(db, &spec).unwrap();
    g.set_commander_rules(CommanderRules::COMMANDER);
    assert_eq!(g.opponents(C).len(), 3);
    g
}

fn seat() -> Value {
    json!({"life":40,"hand":["Island","Shock","Runeclaw Bear"],"library":vec!["Forest";32],
 "battlefield":["Runeclaw Bear","Memnite","Island","Forest"],"graveyard":["Walking Corpse","Shock"]})
}

fn settle(g: &mut Game) -> Result<usize, String> {
    settle_until(g, None)
}

fn settle_until(g: &mut Game, subgame_spell: Option<(PlayerId, &str)>) -> Result<usize, String> {
    let mut steps = 0;
    // A large squad can put one counter trigger on the stack per pair of tokens.
    let limit = 2048;
    for _ in 0..limit {
        if matches!(g.pending(), Decision::GameOver { .. })
            || (matches!(g.pending(), Decision::Priority { .. })
                && g.stack.is_empty()
                && g.cast_window().is_none()
                && subgame_spell.is_none_or(|(actor,name)|
                    g.player(actor).graveyard.iter().any(|&id|g.obj(id).card.name == name)))
        {
            return Ok(steps);
        }
        let p = g.pending().player().ok_or("no seat")?;
        let act = if matches!(g.pending(), Decision::Priority { .. }) && g.cast_window().is_none() {
            Action::Pass
        } else {
            steps += 1;
            practice::bot(g, p)
        };
        g.submit(p, act).map_err(|e| format!("decision {e:?}"))?;
    }
    Err("decision limit".into())
}

fn prefer(a: &Action, actor: PlayerId) -> i32 {
    match a {
        Action::Cast { choices, .. } | Action::Activate { choices, .. } => choices
            .targets
            .iter()
            .flatten()
            .map(|t| match t {
                Target::Player(p) if *p == actor => 3,
                Target::Player(PlayerId(0)) => 10,
                Target::Player(PlayerId(1)) => 9,
                Target::Player(_) => 4,
                _ => 1,
            })
            .max()
            .unwrap_or(0),
        _ => 0,
    }
}

// This is a property of the face being tested. The bot also plays timed
// mana artifacts through a separate path from its preferred suspend list.
fn suspend_from_hand(name: &str) -> bool {
    let face = practice::printing(name).face_script(false);
    face.lines().any(|line| line == "ManaCost:no cost")
        && face.lines().any(|line| line.starts_with("K:Suspend:"))
}

// Complete one legal menu path per offered seat, including the remaining
// targets, cost picks and confirmations. Never submit the first legal action
// as a fallback when a click cannot be completed.
fn finish_target(
    g: &Game,
    parent: &Selection,
    mut answer: practice::Answer,
    id: ObjectId,
    seat: Option<u8>,
    actor: PlayerId,
) -> Result<usize, String> {
    use practice::Answer;
    let name = g.obj(id).card.name.as_str();
    let suspend = suspend_from_hand(name);
    let plays_source = |a: &Action| match a {
        Action::Cast { card, .. } => *card == id,
        // Playing the land back of a modal spell bypasses its entire cast.
        Action::PlayLand { card, .. } => {
            *card == id && g.obj(id).def.types.has(mtg_engine::card::CardType::Land)
        }
        Action::Activate { source, .. } => suspend && *source == id,
        _ => false,
    };
    let submit = |a: Action| -> Result<(), String> {
        let targets = player_targets(std::slice::from_ref(&a));
        if seat.map_or(targets != 0, |k| targets & (1 << (k - 1)) == 0) {
            return Err(format!("menu seat {seat:?}, submitted targets {targets}"));
        }
        let mut trial = g.clone();
        crate::payment::submit(&mut trial, actor, a)
            .map_err(|e| format!("menu submit: {e:?}"))?;
        if suspend {
            advance(&mut trial, |s| s.cast_window().is_some());
        }
        let subgame = matches!(name, "Enter the Dungeon" | "The Countdown Is at One");
        settle_until(&mut trial, subgame.then_some((actor, name)))?;
        if trial.player(actor).hand.contains(&id) || trial.player(actor).graveyard.contains(&id) {
            return Err("menu source did not change zones".into());
        }
        Ok(())
    };
    let mut sel = Selection {
        aiming: parent.aiming,
        variable: parent.variable.clone(),
        first_target: parent.first_target,
        new_targets: parent.new_targets.clone(),
        ..Default::default()
    };
    for clicks in 1..=32 {
        match answer {
            Answer::Submit(a) => {
                if !plays_source(&a) {
                    return Err(format!("menu did not play the source: {a:?}"));
                }
                // The bridge can open a final splice or counter-payment prompt.
                if sel.splice.is_none() && !practice::splice_pool(g, actor, &a).is_empty() {
                    sel = Selection { splice: Some(a), ..Default::default() };
                } else {
                    let extra_mana = practice::counter_payments(g, actor, &a);
                    if !sel.extra_mana.is_empty() || extra_mana.len() < 2 {
                        submit(a)?;
                        return Ok(clicks);
                    }
                    sel = Selection { extra_mana, ..Default::default() };
                }
            }
            Answer::CastPath(p) => sel = p.selection(),
            Answer::HandMenu(Some(card)) => sel = Selection {
                hand_menu: Some(card),
                ..Default::default()
            },
            Answer::Aim(card, alt) => sel = Selection {
                aiming: Some((card, alt)),
                ..Default::default()
            },
            Answer::AimSecond(card, first) => sel = Selection {
                aiming: Some((card, false)),
                first_target: Some(first),
                ..Default::default()
            },
            Answer::ChooseAmount(a) => sel = Selection {
                variable: Some(a),
                ..Default::default()
            },
            Answer::AimAmount(a) => sel = Selection {
                aiming: Some((id, false)),
                variable: Some(a),
                ..Default::default()
            },
            Answer::Pay(a) => {
                sel = Selection {
                    payment: Some(a),
                    ..Default::default()
                }
            }
            Answer::PickNewTarget(t) => sel.new_targets.push(t),
            Answer::Toggle(id) => sel.cards.push(id),
            Answer::SetAmounts(amounts) => sel.amounts = Some(amounts),
            _ => return Err("unhandled followup".into()),
        }
        let menu = practice::menu(g, &sel, false)?;
        let ch = menu
            .choices
            .into_iter()
            .filter(|c| {
                c.key != "cancel"
                    && match &c.answer {
                        Answer::Submit(a) | Answer::Pay(a) => plays_source(a),
                        Answer::PickNewTarget(t) => !sel.new_targets.contains(t),
                        Answer::Toggle(id) => !sel.cards.contains(id),
                        _ => true,
                    }
            })
            .min_by_key(|c| {
                if c.key == "ok" {
                    0
                } else if matches!(c.answer, Answer::Submit(_)) {
                    1
                } else {
                    2
                }
            })
            .ok_or_else(|| format!("no option: {}", menu.kind))?;
        answer = ch.answer;
    }
    Err("target choice loop".into())
}

fn offered(g: &Game, id: ObjectId, wanted: i32, actor: PlayerId) -> Result<(i32, usize), String> {
    use practice::Answer;
    if g.pending().player() != Some(actor) {
        return Err("menu belongs to a different seat".into());
    }
    let mut queue = std::collections::VecDeque::from([(Selection::default(), 0usize)]);
    let button = format!("card:{}", id.0 + 1);
    let mut mask = 0;
    let mut longest = 0;
    for _ in 0..100 {
        let Some((sel, tick)) = queue.pop_front() else {
            break;
        };
        let menu = practice::menu(g, &sel, false)?;
        for ch in menu.choices {
            if (tick == 0 && ch.key != button) || ch.key == "cancel" {
                continue;
            }
            // No player target still requires submitting the actual spell or
            // land. Opening its hand menu alone does not prove it can be played.
            if wanted == 0 {
                let clicks = finish_target(g, &sel, ch.answer, id, None, actor)?;
                return Ok((0, clicks));
            }

            let mut selected = ch
                .key
                .strip_prefix("player:")
                .and_then(|x| x.parse::<u8>().ok());
            // A casting method can commit a forced target directly (e.g. Skull
            // Raid in a duel). Do not accept this if any other target is legal.
            if selected.is_none() && wanted.count_ones() == 1
                && matches!(&ch.answer, Answer::Submit(Action::Cast { .. }))
            {
                let p = PlayerId(wanted.trailing_zeros() as u8);
                let forced = g.legal_actions_of_card(actor, id).iter().all(|a| match a {
                    Action::Cast { choices, .. } =>
                        choices.targets.iter().flatten().copied().eq([Target::Player(p)]),
                    _ => true,
                });
                if forced {
                    selected = Some(p.0 + 1);
                }
            }
            if let Some(k) = selected {
                if k == 0 || k as usize > g.players.len() || g.players[k as usize - 1].lost {
                    return Err(format!("invalid menu seat {k}"));
                }
                let bit = 1 << (k - 1);
                if mask & bit == 0 {
                    let clicks = finish_target(g, &sel, ch.answer, id, Some(k), actor)
                        .map_err(|e| format!("target seat {k}: {e}"))?;
                    longest = longest.max(tick + clicks);
                }
                mask |= bit;
                continue;
            }
            let next = match ch.answer {
                Answer::Aim(card, alt) => Selection {
                    aiming: Some((card, alt)),
                    ..Default::default()
                },
                Answer::AimSecond(card, first) => Selection {
                    aiming: Some((card, false)),
                    first_target: Some(first),
                    ..Default::default()
                },
                Answer::HandMenu(h) => Selection {
                    hand_menu: h,
                    ..Default::default()
                },
                Answer::CastPath(p) => p.selection(),
                Answer::ChooseAmount(a) => Selection {
                    variable: Some(a),
                    ..Default::default()
                },
                Answer::AimAmount(a) => Selection {
                    aiming: Some((id, false)),
                    variable: Some(a),
                    ..Default::default()
                },
                _ => continue,
            };
            queue.push_back((next, tick + 1));
        }
        if mask != 0 && mask == wanted {
            return Ok((mask, longest));
        }
    }
    Err(format!("seat options {mask}, expected {wanted}"))
}

fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..1500 {
        if done(g) {
            return;
        }
        let (who, a) = mtg_engine::scenario::default_answer(g).expect("game ended during setup");
        g.submit(who, a).unwrap();
    }
    panic!("setup timeout");
}

fn fund(g: &mut Game, p: PlayerId) {
    for color in 0..6 {
        g.players[p.0 as usize]
            .pool
            .add_n(Mana::new(color, None, ManaVia::Effect), 4);
    }
}

fn priority(g: &Game) -> bool {
    matches!(g.pending(), Decision::Priority { player: C })
}

pub(crate) fn mesa_prepare(
    g: &mut Game, db: &mut CardDb, row: &Value, viewer: PlayerId, other: PlayerId,
) {
    use mtg_engine::Step;
    if row["name"] == "Ashaya's Enduring Bond" {
        // The effect probe adds a legend on a separate clone. Exercise the
        // same prerequisite on the AI / interactive and four-seat boards.
        let spell = g.player(viewer).hand[0];
        assert_eq!(g.obj(spell).card.name, row["name"]);
        let castable = |s: &Game| s.legal_actions_of_card(viewer, spell)
            .iter().any(|a| matches!(a, Action::Cast { .. }));
        assert!(!castable(g), "legendary sorcery offered without a legend");
        assert!(!matches!(practice::bot(g, viewer), Action::Cast { card, .. } if card == spell));
        let legend = db.get("Isamaru, Hound of Konda").unwrap();
        let mut opponent = g.clone();
        opponent.create_card(other, legend.clone(), mtg_engine::Zone::Battlefield);
        opponent.refresh();
        assert!(!castable(&opponent), "an opponent's legend enabled the sorcery");
        g.create_card(viewer, legend, mtg_engine::Zone::Battlefield);
        g.refresh();
        assert!(castable(g), "own legendary creature did not enable the sorcery");
    }
    let Some(case)=row["mesa_setup"].as_str() else {return};
    let at_priority=|s:&Game| matches!(s.pending(),Decision::Priority{player} if player==viewer);
    match case {
        "from_graveyard" => assert_eq!(g.obj(g.player(viewer).graveyard[0]).card.name,row["name"]),
        "deal" => {
            g.submit(viewer,Action::cast(g.player(viewer).hand[1],vec![Target::Player(other)])).unwrap();
            advance(g,|s|at_priority(s)&&s.stack.is_empty());
        }
        "spell_stack"|"shock_card"|"artifact"|"morph" => {
            if matches!(case,"artifact"|"morph"){
                advance(g,|s|s.active==other&&s.step==Step::Main1&&s.pending().player()==Some(other));
            }else{advance(g,|s|matches!(s.pending(),Decision::Priority{player} if player==other));}
            fund(g,other);
            let id=g.player(other).hand[0];
            let action=match case {
                "shock_card" => Action::cast(id,vec![Target::Object(*g.battlefield.iter().find(|&&c|g.obj(c).controller==viewer&&g.is_creature(c)).unwrap())]),
                "spell_stack" => Action::cast(id,vec![Target::Player(viewer)]),
                "artifact"=>Action::cast(id,vec![]),
                _=>g.legal_actions_of_card(other,id).into_iter().find(|a|matches!(a,Action::Cast{choices,..} if choices.face_down)).expect("cast face down"),
            };
            g.submit(other,action).unwrap();
            advance(g,|s|at_priority(s)&&s.stack.is_empty()==(case=="morph"));
        }
        "postcombat"|"flying"|"attack_own"|"unblocked" => {
            let (attacker,target,unit)=if case=="attack_own"{(viewer,other,"Runeclaw Bear")}else{(other,viewer,if case=="flying"{"Wind Drake"}else{"Rumbling Baloth"})};
            advance(g,|s|s.active==attacker&&matches!(s.pending(),Decision::DeclareAttackers{..}));
            let id=*g.battlefield.iter().find(|&&c|g.obj(c).controller==attacker&&g.obj(c).card.name==unit).unwrap();
            g.submit(attacker,Action::DeclareAttackers{attackers:vec![(id,Target::Player(target))]}).unwrap();
            let step=if case=="postcombat"{Step::Main2}else{Step::DeclareBlockers};
            advance(g,|s|s.step==step&&at_priority(s));
        }
        "opposing_main" => advance(g,|s|s.active==other && s.step==Step::Main1 && at_priority(s)),
        "discard" => {
            g.submit(viewer,Action::cast(g.player(viewer).hand[1],vec![])).unwrap();
            advance(g,|s|matches!(s.pending(),Decision::PickCards{..}));
            let cards=g.player(viewer).hand[1..].to_vec();
            g.submit(viewer,Action::PickCards{cards}).unwrap();
            advance(g,|s|at_priority(s)&&s.stack.is_empty());
            fund(g,viewer);
        }
        "activated" => {
            advance(g,|s|s.pending().player()==Some(other));
            let id=*g.battlefield.iter().find(|&&x|g.obj(x).controller==other&&g.obj(x).card.name=="Prodigal Sorcerer").unwrap();
            let a=g.legal_actions_of_card(other,id).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().copied().eq([Target::Player(viewer)]))).unwrap();
            g.submit(other,a).unwrap();
            advance(g,|s|at_priority(s)&&!s.stack.is_empty());
        }
        _=>panic!("unknown mesa setup {case}"),
    }
}

pub(crate) fn prepare_target(g: &mut Game, row: &Value, caster: PlayerId, other: PlayerId) {
    if row["tap_foe"] == true {
        let card = *g.battlefield.iter().find(|&&x| g.obj(x).controller == other && g.is_creature(x)).unwrap();
        g.dev(mtg_engine::DevOp::Tap { card, tapped: true }).unwrap();
    }
    let name = g.player(caster).hand.first().map(|&id|g.obj(id).card.name.as_str()).unwrap_or("").to_string();
    if let Some(turns) = row["turns_taken"].as_u64() {
        g.track.turns_taken.insert(caster, turns.try_into().unwrap());
    }
    match row["terra_setup"].as_str() {
        Some("kill") => {
            let id = *g.battlefield.iter().find(|&&id| g.obj(id).controller == other
                && g.obj(id).card.name == "Runeclaw Bear").unwrap();
            g.submit(caster, Action::cast(g.player(caster).hand[1], vec![Target::Object(id)])).unwrap();
            advance(g, |s| s.pending().player() == Some(caster) && s.stack.is_empty());
            assert!(!g.battlefield.contains(&id));
        }
        Some("own_spell") => {
            let id = g.player(caster).hand[1];
            let targets = if g.obj(id).card.name == "Shock" { vec![Target::Player(other)] } else { vec![] };
            g.submit(caster, Action::cast(id,targets)).unwrap();
            assert_eq!(g.stack.len(), 1);
            assert_eq!(g.pending().player(), Some(caster));
        }
        Some("pass") => advance(g, |s| s.active == other && s.step == mtg_engine::Step::Upkeep
            && matches!(s.pending(), Decision::Priority { player } if player == caster)),
        Some("attack" | "blocked") => prepare_attack(g, caster, other, row["terra_setup"] == "blocked"),
        Some("glyph") | None => {}
        other => panic!("unsupported setup {other:?}"),
    }
    if name == "For the Common Good" {
        let helper = g.player(caster).hand[1];
        g.submit(caster, Action::cast(helper, vec![])).unwrap();
        advance(g, |s| s.pending().player() == Some(caster) && s.stack.is_empty());
        assert!(g.battlefield.iter().any(|&id|g.obj(id).controller==caster && g.obj(id).token));
    }
    if name == "Glyph of Destruction" || name == "Glyph of Life" || row["terra_setup"] == "glyph" {
        let wall = *g.battlefield.iter().find(|&&id|g.obj(id).controller==caster && g.obj(id).card.name=="Wall of Wood").unwrap();
        let blocker_test = if row["terra_setup"] == "glyph" { "Runeclaw Bear" } else { "Rumbling Baloth" };
        let attacker = *g.battlefield.iter().find(|&&id|g.obj(id).controller==other && g.obj(id).card.name==blocker_test).unwrap();
        advance(g, |s|s.active==other && matches!(s.pending(),Decision::DeclareAttackers{..}));
        g.submit(other, Action::DeclareAttackers{attackers:vec![(attacker, Target::Player(caster))]}).unwrap();
        advance(g, |s|matches!(s.pending(),Decision::DeclareBlockers{player,..} if player==caster));
        g.submit(caster,Action::DeclareBlockers{blocks:vec![(wall,attacker)]}).unwrap();
        advance(g,|s| (name != "Glyph of Reincarnation" || s.step == mtg_engine::Step::Main2)
            && matches!(s.pending(),Decision::Priority{player} if player==caster));
    }
    if row["pre_aura"] == true {
        let card = *g.battlefield.iter().find(|&&x| g.obj(x).controller == caster && g.obj(x).card.name == "Runeclaw Bear").unwrap();
        let aura = *g.player(caster).hand.iter().find(|&&x| g.obj(x).card.name == "Holy Strength").unwrap();
        g.submit(caster, Action::cast(aura, vec![Target::Object(card)])).unwrap();
        advance(g, |s| s.pending().player() == Some(caster) && s.stack.is_empty());
        assert!(g.battlefield.iter().any(|&x| g.obj(x).attached_to == Some(card)));
    }
}

pub(crate) fn prepare_attack(g: &mut Game, caster: PlayerId, opponent: PlayerId, blocked: bool) {
    let creature = |p, name: &str| *g.battlefield.iter()
        .find(|&&id| g.obj(id).controller == p && g.obj(id).card.name == name).unwrap();
    let bear = creature(caster,"Runeclaw Bear");
    let baloth = creature(opponent,"Rumbling Baloth");
    advance(g, |s| matches!(s.pending(), Decision::DeclareAttackers{..}));
    g.submit(caster, Action::DeclareAttackers {attackers:vec![(bear,Target::Player(opponent))]}).unwrap();
    if blocked {
        advance(g, |s| matches!(s.pending(), Decision::DeclareBlockers{..}));
        g.submit(opponent, Action::DeclareBlockers {blocks:vec![(baloth,bear)]}).unwrap();
    }
    advance(g, |s| matches!(s.pending(),Decision::Priority{player} if player==caster));
}

fn context(db: &mut CardDb, r: &Value, n: &str, actor: PlayerId) -> Game {
    let other = PlayerId(actor.0 + 1);
    let duel = actor == PlayerId(0);
    let priority = |g:&Game| matches!(g.pending(), Decision::Priority{player} if player == actor);
    if r["source"] == "table_cases" || r["source"] == "host_cases" {
        // Keep the two-seat cast prerequisites, but move the caster and
        // opponent to seats 3 and 4, including the active seat for responses.
        let mut spec = r["fixture"].clone();
        if duel {
            let mut g = mtg_engine::scenario::build(db, &serde_json::from_value(spec).unwrap()).unwrap();
            assert_eq!(g.opponents(actor).len(), 1);
            crate::wire::table_tests::setup(&mut g, n, db, actor, other);
            return g;
        }
        let extra = if matches!(n, "Enter the Dungeon" | "The Countdown Is at One") {
            json!({"life":40, "library":vec!["Island";8]})
        } else {
            seat()
        };
        let active = spec["start"]["active"].as_u64().unwrap();
        spec["start"]["active"] = json!(active + 2);
        let players = spec["players"].as_array_mut().unwrap();
        players.insert(0, extra.clone());
        players.insert(0, extra);
        let mut g = mtg_engine::scenario::build(db, &serde_json::from_value(spec).unwrap()).unwrap();
        g.set_commander_rules(CommanderRules::COMMANDER);
        assert_eq!(g.opponents(actor).len(), 3);
        crate::wire::table_tests::setup(&mut g, n, db, actor, other);
        return g;
    }
    let a = seat();
    let mut c = seat();
    c["hand"] = json!([n, "Island", "Shock", "Runeclaw Bear"]);
    c["battlefield"] = json!([
        "Runeclaw Bear",
        "Memnite",
        "Island",
        "Forest",
        "Swamp",
        "Mountain",
        "Plains",
        "Wastes",
        "Bone Saw"
    ]);
    let mut d = seat();
    if let Some(ps) = r["fixture"]["players"].as_array() {
        c = ps[0].clone();
        d = ps[1].clone();
    }
    let attack = r["combat"] == true
        || matches!(
            n,
            "Barge In"
                | "Boros Fury-Shield"
                | "Condemn"
                | "Disharmony"
                | "Excise"
                | "Gorilla War Cry"
                | "Scorching Winds"
                | "Soul Nova"
                | "Dreadmaw's Ire"
                | "Fire and Brimstone"
                | "Heavy Fog"
                | "Helicarrier Strike"
                | "Rally the Troops"
                | "Smashing Spree"
                | "Spinal Embrace"
                | "Treacherous Greed"
                | "Yare"
        );
    let stacked = r["stack_subject"].as_str();
    let permanent = stacked.is_some_and(|card| !matches!(card, "Shock" | "Lava Spike"));
    let response = stacked.is_some()
        || matches!(
            n,
            "Bolt Bend"
                | "Counterbore"
                | "Deflecting Swat"
                | "Ertai's Scorn"
                | "Fold into Aether"
                | "Force of Negation"
                | "Frightful Delusion"
                | "Fuel for the Cause"
                | "Fury Storm"
                | "Hinder"
                | "Lapse of Certainty"
                | "Lure of Prey"
                | "Memory Lapse"
                | "Needle Drop"
                | "Out of Bounds"
                | "Outwit"
                | "Overwhelming Denial"
                | "Rebound"
                | "Reject Imperfection"
                | "Remand"
                | "Reroute"
                | "Interdict"
                | "Spell Crumple"
                | "Swerve"
        );
    if attack
        || response
        || matches!(
            n,
            "Necrologia"
                | "Reset"
                | "Mutant's Prey"
                | "Even the Odds"
                | "Goblin Grenade"
                | "Bring Down"
        )
    {
        c = seat();
        c["hand"] = json!([n, "Runeclaw Bear"]);
        d = seat();
        d["battlefield"] = json!(["Rumbling Baloth", "Prodigal Sorcerer", "Mountain"]);
        if n == "Even the Odds" {
            c["battlefield"] = json!([])
        }
        if n == "Goblin Grenade" {
            c["battlefield"] = json!(["Universal Automaton"])
        }
    }
    match n {
        "Grim Return" => c["hand"] = json!([n, "Shock"]),
        "Lava Blister" => d["battlefield"] = json!(["Command Tower"]),
        "Restore" => d["graveyard"] = json!(["Island"]),
        _ => {}
    }
    if let Some(subject) = stacked {
        d["hand"] = json!(["Island", subject, "Runeclaw Bear"]);
        c["hand"] = json!([n, "Counterspell", "Runeclaw Bear"]);
    }
    if n == "Ancestral Vision" {
        c["library"] = json!(vec!["Island"; 5]);
    }
    if n == "Gideon's Defeat" { d["battlefield"] = json!(["Elite Vanguard", "Plains"]); }
    let mut g = if duel {
        let spec = json!({"name":"duel","players":[c,d],
            "start":{"turn":5,"active":0,"phase":"main1"}});
        let game = mtg_engine::scenario::build(db, &serde_json::from_value(spec).unwrap()).unwrap();
        assert_eq!(game.opponents(actor).len(), 1);
        game
    } else {
        table(db, json!([a, a, c, d]))
    };
    prepare_target(&mut g, r, actor, other);
    mesa_prepare(&mut g, db, r, actor, other);
    hand_fixtures::prepare(&mut g, db, r, actor, other);
    if matches!(n, "Duelist's Flame" | "Ride Down" | "Tears of Rage") {
        prepare_attack(&mut g, actor, other, n != "Tears of Rage");
    }
    let caster = other;
    if response {
        if permanent || matches!(n, "Lure of Prey" | "Reverberation") {
            advance(&mut g, |s| {
                s.active == caster
                    && s.step == mtg_engine::Step::Main1
                    && s.pending().player() == Some(caster)
            });
        } else {
            g.submit(actor, Action::Pass).unwrap();
        }
        fund(&mut g, caster);
        let answer = match n {
            "Reroute" | "Interdict" => {
                let id = *g
                    .battlefield
                    .iter()
                    .find(|&&x| g.obj(x).card.name == "Prodigal Sorcerer")
                    .unwrap();
                g.legal_actions_of_card(caster, id)
                    .into_iter()
                    .find(|act| {
                        matches!(act,Action::Activate{choices,..}
                        if choices.targets.iter().flatten().any(|t| *t==Target::Player(actor)))
                    })
                    .unwrap()
            }
            "Lure of Prey" => Action::cast(g.player(caster).hand[2], vec![]),
            "Teferi's Response" => {
                let land = *g.battlefield.iter().find(|&&id| g.obj(id).controller == actor && g.obj(id).card.name == "Forest").unwrap();
                Action::cast(g.player(caster).hand[1], vec![Target::Object(land)])
            }
            _ if permanent => Action::cast(g.player(caster).hand[1], vec![]),
            _ => Action::cast(g.player(caster).hand[1], vec![Target::Player(actor)]),
        };
        g.submit(caster, answer).unwrap();
        if n == "Needle Drop" {
            settle(&mut g).unwrap();
        }
        advance(&mut g, priority);
    } else if attack {
        let attacker = if n == "Treacherous Greed" { actor } else { caster };
        advance(&mut g, |s| {
            s.active == attacker && matches!(s.pending(), Decision::DeclareAttackers { .. })
        });
        let id = *g
            .battlefield
            .iter()
            .find(|&&x| g.obj(x).controller == attacker && g.is_creature(x))
            .unwrap();
        let to = if attacker == actor { if duel { other } else { PlayerId(0) } } else { actor };
        g.submit(
            attacker,
            Action::DeclareAttackers {
                attackers: vec![(id, Target::Player(to))],
            },
        )
        .unwrap();
        advance(&mut g, |s| {
            priority(s) && (n != "Treacherous Greed" || s.step == mtg_engine::Step::Main2)
        });
    } else if n == "Grim Return" {
        let target = *g
            .battlefield
            .iter()
            .find(|&&x| g.obj(x).card.name == "Memnite")
            .unwrap();
        fund(&mut g, actor);
        g.submit(
            actor,
            Action::cast(g.player(actor).hand[1], vec![Target::Object(target)]),
        )
        .unwrap();
        settle(&mut g).unwrap();
    } else if n == "Reset" {
        advance(&mut g, |s| {
            priority(s) && s.active == caster && s.step == mtg_engine::Step::Main1
        });
    } else if n == "Necrologia" {
        advance(&mut g, |s| priority(s) && s.step == mtg_engine::Step::End);
    } else if n == "Mutant's Prey" {
        let card = *g
            .battlefield
            .iter()
            .find(|&&x| g.obj(x).controller == actor && g.is_creature(x))
            .unwrap();
        g.dev(mtg_engine::DevOp::Counters {
            card,
            kind: mtg_engine::card::CounterKind::P1P1,
            delta: 1,
        })
        .unwrap();
        g.refresh();
    }
    fund(&mut g, actor);
    g
}

fn player_targets(actions: &[Action]) -> i32 {
    let mut mask = 0;
    for action in actions {
        if let Action::Cast { choices, .. } = action {
            for target in choices.targets.iter().flatten() {
                if let Target::Player(p) = target {
                    mask |= 1 << p.0;
                }
            }
        }
    }
    mask
}

fn probe(db: &mut CardDb, r: &Value) -> Result<Value, String> {
    let n = r["name"].as_str().unwrap();
    let count = r.get("seats").map(|v| v.as_u64().unwrap()).unwrap_or(4);
    let actor = match count { 2 => PlayerId(0), 4 => C, _ => return Err("expected 2 or 4 seats".into()) };
    let mut g = context(db, r, n, actor);
    assert_eq!(g.players.len(), count as usize);
    if practice::needs_card_library(n) {
        g.set_card_library(practice::test_library());
    }
    let id = if r["mesa_setup"]=="from_graveyard" {g.player(actor).graveyard[0]}else{g.player(actor).hand[0]};
    assert_eq!(g.obj(id).card.name, n);
    let suspend = suspend_from_hand(n);
    if g.pending().player() != Some(actor) {
        return Err("setup priority".into());
    }
    let actions = g.legal_actions_of_card(actor, id);
    let moves: Vec<_> = actions
        .iter()
        .filter(|a| {
            matches!(a, Action::Cast { .. })
                || matches!(a, Action::PlayLand { .. }) && g.obj(id).def.types.has(mtg_engine::card::CardType::Land)
                || suspend && matches!(a, Action::Activate { .. })
        })
        .collect();
    let pick = moves
        .iter()
        .copied()
        .max_by_key(|a| prefer(a, actor))
        .ok_or("needs cast setup")?;
    let seats = player_targets(&actions);
    let menu = offered(&g, id, seats, actor);
    // After the first opponent leaves, IDs must not be renumbered. Recompute
    // legal targets because a static effect can also leave with its owner.
    let mut after_exit = 0i32;
    if count == 4 && seats & 1 != 0 {
        let mut three = g.clone();
        three.concede(PlayerId(0)).unwrap();
        assert_eq!(three.opponents(actor).len(), 2);
        assert!(priority(&three));
        after_exit = player_targets(&three.legal_actions_of_card(actor, id));
        assert_eq!(after_exit & 1, 0, "eliminated seat offered");
        if after_exit != 0 {
            let (actual, _) =
                offered(&three, id, after_exit, actor).map_err(|s| format!("after exit: {s}"))?;
            assert_eq!(actual, after_exit);
        }
    }
    let before = g.clone();
    crate::payment::submit(&mut g, actor, pick.clone()).map_err(|e| format!("play {e:?}"))?;
    if suspend {
        advance(&mut g, |s| s.cast_window().is_some());
        if n == "Ancestral Vision" {
            assert!(g.player(actor).library.len() < 3);
        }
    }
    let subgame = matches!(n, "Enter the Dungeon" | "The Countdown Is at One");
    let steps = settle_until(&mut g, subgame.then_some((actor, n)))?;
    if subgame {
        assert!(g.player(actor).graveyard.iter().any(|&id| g.obj(id).card.name == n));
        assert_eq!(life(&g), life(&before));
        if n == "Enter the Dungeon" {
            assert_eq!(g.player(actor).hand.len(), 2);
        }
    }
    if n=="One with Death" {
        assert!(g.player(actor).lost);
        assert!((0..count).map(|i| PlayerId(i as _)).filter(|&p|p!=actor).all(|p|!g.player(p).lost));
        assert_eq!(matches!(g.pending(), Decision::GameOver{..}),count==2);

    }
    if n == "Ancestral Vision" {
        assert!(!g.player(actor).lost && g.player(actor).library.len() == 2);
    }
    if g.player(actor).hand.contains(&id) {
        return Err("source still in hand".into());
    }
    let mut evidence = json!({"steps":steps,"targets":seats,"after_exit":after_exit});
    if r.get("seats").is_some() {
        let effect = r["baseline_extra"] == true && hand_extra::verify(&before,&g,id,actor,pick);
        evidence["actor"] = json!(actor.0 + 1);
        evidence["action"] = json!(match pick {
            Action::Cast{..} => "cast", Action::PlayLand{..} => "land",
            Action::Activate{..} if suspend => "suspend", _=>unreachable!(),
        });
        evidence["before"] = snapshot(&before);
        evidence["after"] = snapshot(&g);
        evidence["effect_asserted"] = json!(effect);
    }
    if n=="One with Death" { evidence["survivors"]=json!(count-1); evidence["eliminated"]=json!(actor.0 + 1); }
    match menu {
        Ok((mask, ticks)) => {
            evidence["menu"] = json!(mask);
            evidence["ticks"] = json!(ticks);
        }
        Err(e) => evidence["menu_error"] = json!(e),
    }
    Ok(evidence)
}

// Compact public results for comparing deterministic retries. No card
// names from hidden zones are exported.
fn snapshot(g: &Game) -> Value {
    json!({"life":life(g),"battlefield":g.battlefield.len(),"stack":g.stack.len(),
        "hand":g.players.iter().map(|p|p.hand.len()).collect::<Vec<_>>(),
        "graveyard":g.players.iter().map(|p|p.graveyard.len()).collect::<Vec<_>>(),
        "library":g.players.iter().map(|p|p.library.len()).collect::<Vec<_>>(),
        "terminal":matches!(g.pending(),Decision::GameOver{..})})
}

fn ai_lethal(db: &mut CardDb) {
    for enemy in [0usize, 1, 3] {
        let ps = json!([{"library":["Forest"]},{"library":["Forest"]},{"battlefield":["Prodigal Sorcerer"],"library":["Forest"]},{"library":["Forest"]}]);

        let mut g = table(db, ps);
        g.players[enemy].life = 1;
        let a = practice::bot(&g, C);
        assert!(
            matches!(&a,Action::Activate{choices,..} if choices.targets.iter().flatten().any(|t|*t==Target::Player(PlayerId(enemy as u8)))),
            "seat {}: {a:?}",
            enemy + 1
        );
        g.submit(C, a).unwrap();
        settle(&mut g).unwrap();
        assert!(g.players[enemy].lost);
        assert_eq!(g.opponents(C).len(), 2);
    }
}

fn focused(db: &mut CardDb, name: &str) -> Game {
    let mut g = table(
        db,
        json!([seat(),seat(),{"hand":[name],"library":vec!["Forest";15]},seat()]),
    );
    fund(&mut g, C);
    g
}

fn play(g: &mut Game) {
    let id = g.player(C).hand[0];
    let act = g
        .legal_actions_of_card(C, id)
        .into_iter()
        .find(|a| matches!(a, Action::Cast { .. }))
        .unwrap();
    g.submit(C, act).unwrap();
}

fn life(g: &Game) -> Vec<i32> {
    g.players.iter().map(|p| p.life).collect()
}

fn effects(db: &mut CardDb) {
    for (name, expected) in [
        ("Gray Merchant of Asphodel", [38, 38, 46, 38]),
        ("Dragon's Approach", [37, 37, 40, 37]),
        ("Sizzle", [37, 37, 40, 37]),
        ("Boltwave", [37, 37, 40, 37]),
        ("Flame Rift", [36, 36, 36, 36]),
    ] {
        let mut g = focused(db, name);
        play(&mut g);
        settle(&mut g).unwrap();
        assert_eq!(life(&g), expected, "{name}");
    }
    let mut g = focused(db, "Syphon Mind");
    play(&mut g);
    settle(&mut g).unwrap();
    for p in &g.players {
        assert_eq!(p.hand.len(), if p.id == C { 3 } else { 2 }, "{p:?}");
    }
}

// The cast can be untargeted while an ability on the permanent has
// several legal opponents. Rebuild the choices after a concession.
fn activated_targets(db: &mut CardDb) {
    for name in ["Thoughtcutter Agent", "Endbringer", "Dawnglare Invoker"] {
        let mut g = table(
            db,
            json!([seat(),seat(),{"hand":["Forest"],"battlefield":[name],"library":["Island"]},seat()]),
        );
        fund(&mut g, C);
        let id = *g
            .battlefield
            .iter()
            .find(|&&id| g.obj(id).card.name == name)
            .unwrap();
        for departed in [false, true] {
            if departed {
                g.concede(PlayerId(0)).unwrap();
            }
            let moves = g.legal_actions_of_card(C, id);
            for seat in 0..4 {
                let player = PlayerId(seat);
                let action = moves.iter().find(|a| {
                    matches!(a,Action::Activate {choices,..}
                    if choices.targets.iter().flatten().copied().eq([Target::Player(player)]))
                });
                if departed && seat == 0 {
                    assert!(action.is_none(), "{name}: eliminated seat");
                    continue;
                }
                let mut branch = g.clone();
                branch
                    .submit(
                        C,
                        action
                            .unwrap_or_else(|| panic!("{name}: missing target {seat}"))
                            .clone(),
                    )
                    .unwrap();
                settle(&mut branch).unwrap();
                if name == "Dawnglare Invoker" {
                    for &card in &branch.battlefield {
                        if branch.is_creature(card) {
                            assert_eq!(
                                branch.obj(card).tapped,
                                branch.obj(card).controller == player,
                                "{name}: seat {seat}"
                            );
                        }
                    }
                } else {
                    for p in &branch.players {
                        assert_eq!(
                            p.life,
                            g.player(p.id).life - i32::from(p.id == player),
                            "{name}: seat {seat}"
                        );
                    }
                }
            }
        }
    }
}

fn votes(db: &mut CardDb) {
    use mtg_engine::decision::Purpose;
    let mut g = focused(db, "Orchard Elemental");
    play(&mut g);
    let mut votes = vec![];
    for _ in 0..25 {
        if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
            break;
        }
        let p = g.pending().player().unwrap();
        let a = match g.pending() {
            Decision::Priority { .. } => Action::Pass,
            Decision::PickOptions {
                purpose: Purpose::Vote,
                ..
            } => {
                let m = practice::menu(&g, &Selection::default(), false).unwrap();
                assert!(m.choices.iter().any(|c| c.label.contains("丰收")));
                votes.push(p.0);
                Action::PickOptions {
                    picks: vec![p.0 as usize % 2],
                }
            }
            x => panic!("{x:?}"),
        };
        g.submit(p, a).unwrap();
    }
    assert_eq!(votes, [2, 3, 0, 1]);
    assert_eq!(life(&g), [40, 40, 46, 40]);
    let id = *g
        .battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == "Orchard Elemental")
        .unwrap();
    assert_eq!(g.card_view(id).power, Some(6));
}

fn steal(db: &mut CardDb) -> (Game, Vec<ObjectId>) {
    let mut g = focused(db, "Blatant Thievery");
    let targets: Vec<_> = g
        .opponents(C)
        .iter()
        .map(|&p| {
            *g.battlefield
                .iter()
                .find(|&&x| g.obj(x).controller == p && g.is_creature(x))
                .unwrap()
        })
        .collect();
    let id = g.player(C).hand[0];
    let act = g
        .legal_actions_of_card(C, id)
        .into_iter()
        .find(|a| {
            let Action::Cast { choices, .. } = a else {
                return false;
            };
            let picked = choices.targets.iter().flatten();
            picked.clone().count() == 3
                && targets
                    .iter()
                    .all(|x| picked.clone().any(|t| *t == Target::Object(*x)))
        })
        .expect("one per opponent");
    g.submit(C, act).unwrap();
    settle(&mut g).unwrap();
    for &id in &targets {
        assert_eq!(g.card_view(id).controller, C);
    }
    (g, targets)
}

fn ownership(db: &mut CardDb) {
    let (mut g, targets) = steal(db);
    let gone = g.obj(targets[0]).owner;
    g.concede(gone).unwrap();
    assert!(!g.battlefield.contains(&targets[0]));
    assert_eq!(g.opponents(C).len(), 2);
    g.concede(C).unwrap();
    for &id in &targets[1..] {
        assert!(g.battlefield.contains(&id));
        assert_eq!(g.card_view(id).controller, g.obj(id).owner);
    }
}

fn multiple_claims(db: &mut CardDb) {
    use mtg_engine::Zone;
    let (mut g, _) = steal(db);
    let id = *g
        .battlefield
        .iter()
        .find(|&&id| {
            g.obj(id).controller == C && g.obj(id).owner == PlayerId(0) && g.is_creature(id)
        })
        .unwrap();
    let d = PlayerId(3);
    advance(&mut g, |s| {
        s.active == d && s.step == mtg_engine::Step::Main1 && s.pending().player() == Some(d)
    });
    fund(&mut g, d);
    let take = g.create_card(d, db.get("Act of Treason").unwrap(), Zone::Hand);
    g.submit(d, Action::cast(take, vec![Target::Object(id)]))
        .unwrap();
    settle(&mut g).unwrap();
    assert_eq!(g.obj(id).controller, d);
    let mut early = g.clone();
    early.concede(C).unwrap();
    assert_eq!(early.obj(id).controller, d);
    early.concede(d).unwrap();
    assert_eq!(early.obj(id).controller, PlayerId(0));
    g.concede(d).unwrap();
    assert_eq!(g.obj(id).controller, C);
    g.concede(C).unwrap();
    assert_eq!(g.obj(id).controller, PlayerId(0));
    // Entering under our control is not the same as taking an existing creature.
    let mut g = focused(db, "Reanimate");
    let id = g.player(C).hand[0];
    let p = PlayerId(0);
    let dead = g.player(p).graveyard[0];
    g.submit(C, Action::cast(id, vec![Target::Object(dead)]))
        .unwrap();
    settle(&mut g).unwrap();
    let raised = g.obj(dead).moved_to.unwrap();
    assert_eq!(g.obj(raised).controller, C);
    assert_eq!(g.obj(raised).owner, p);
    g.concede(C).unwrap();
    assert_eq!(g.obj(g.obj(raised).moved_to.unwrap()).zone, Zone::Exile);
}

fn target_choice(db: &mut CardDb) {
    let g = focused(db, "Skull Raid");
    let id = g.player(C).hand[0];
    let dialog = practice::menu(
        &g,
        &Selection {
            hand_menu: Some(id),
            ..Default::default()
        },
        false,
    )
    .unwrap();
    let (id, alt) = dialog
        .choices
        .into_iter()
        .find_map(|ch| match ch.answer {
            practice::Answer::Aim(id, alt) => Some((id, alt)),
            _ => None,
        })
        .expect("cast must not silently choose a rival");
    let menu = practice::menu(
        &g,
        &Selection {
            aiming: Some((id, alt)),
            ..Default::default()
        },
        false,
    )
    .unwrap();
    let mut targets = vec![];
    for ch in menu.choices {
        let Some(seat) = ch
            .key
            .strip_prefix("player:")
            .and_then(|s| s.parse::<u8>().ok())
        else {
            continue;
        };
        let practice::Answer::Submit(action) = ch.answer else {
            panic!("expected target")
        };
        let mut branch = g.clone();
        crate::payment::submit(&mut branch, C, action).unwrap();
        settle(&mut branch).unwrap();
        for p in branch.opponents(C) {
            assert_eq!(
                branch.player(p).hand.len(),
                if p.0 + 1 == seat { 1 } else { 3 }
            );
        }
        targets.push(seat);
    }
    targets.sort();
    assert_eq!(targets, [1, 2, 4]);
}

fn simultaneous(db: &mut CardDb) {
    let w = json!({"battlefield":["Soul Warden"],"hand":["Memnite"],"library":["Forest"]});
    let mut g = table(db, json!([w, w, w, w]));
    play(&mut g);
    advance(&mut g, |s| s.stack.len() == 4);
    assert_eq!(
        g.stack.iter().map(|a| a.controller.0).collect::<Vec<_>>(),
        [2, 3, 0, 1]
    );
    settle(&mut g).unwrap();
    assert_eq!(life(&g), [41; 4]);
}

fn combat(db: &mut CardDb) {
    let mut g = table(
        db,
        json!([{}, {}, {"battlefield":["Broodbirth Viper"],"library":["Forest","Island","Swamp","Forest"]},{}]),
    );
    let v = g.battlefield[0];
    advance(&mut g, |s| {
        matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    let m = practice::menu(&g, &Selection::default(), false).unwrap();
    for p in [1, 2, 4] {
        assert!(m
            .choices
            .iter()
            .any(|c| c.key == format!("attack:{}:player:{p}", v.0 + 1)))
    }
    g.submit(
        C,
        Action::DeclareAttackers {
            attackers: vec![(v, Target::Player(PlayerId(0)))],
        },
    )
    .unwrap();
    for _ in 0..40 {
        if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
            break;
        }
        let p = g.pending().player().unwrap();
        let act = match g.pending() {
            Decision::Priority { .. } => Action::Pass,
            Decision::PickOptions { .. } => Action::yes(true),
            _ => mtg_engine::scenario::default_answer(&g).unwrap().1,
        };
        g.submit(p, act).unwrap();
    }
    let attackers = &g.combat.as_ref().unwrap().attackers;
    assert_eq!(attackers.len(), 3);
    for p in g.opponents(C) {
        assert!(attackers
            .iter()
            .any(|&(id, t)| t == Target::Player(p) && g.obj(id).tapped));
    }
    advance(&mut g, |s| s.step == mtg_engine::Step::Main2);
    assert_eq!(g.battlefield.len(), 1);
    assert_eq!(life(&g), [37, 37, 40, 37]);
}

#[test]
fn suspended_mana_artifacts() {
    let mut db = practice::catalog_db(&[]);
    for name in ["Lotus Bloom", "Mox Tantalite", "Sol Talisman"] {
        for count in [2, 4] {
            let actor = PlayerId(count - 2);
            let mut players = vec![json!({"library":vec!["Forest";16]});count as usize];
            players[actor.0 as usize]["hand"] = json!([name]);
            let spec = serde_json::from_value(json!({"name":"suspend", "players":players,
                "start":{"turn":5,"active":actor.0,"phase":"main1"}})).unwrap();
            let mut g = mtg_engine::scenario::build(&mut db, &spec).unwrap();
            fund(&mut g, actor);
            let id = g.player(actor).hand[0];
            assert!(suspend_from_hand(name));
            let (targets, clicks) = offered(&g, id, 0, actor).unwrap();
            assert!(targets == 0 && clicks > 0);
            let answer = practice::bot(&g, actor);
            assert!(matches!(answer, Action::Activate{source,..} if source == id),
                "{name} at {count} seats: {answer:?}");
            crate::payment::submit(&mut g, actor, answer).unwrap();
            assert!(g.player(actor).hand.is_empty());
            assert!(g.battlefield.is_empty());
            advance(&mut g, |s| s.cast_window().is_some());
            let menu = practice::menu(&g, &Selection::default(), false).unwrap();
            assert!(menu.choices.iter().any(|c| c.key == "yes"));
            assert!(menu.choices.iter().any(|c| c.key == "no"));
            settle(&mut g).unwrap();
            assert!(g.battlefield.iter().any(|&c| g.obj(c).controller == actor
                && g.obj(c).card.name == name), "{name} did not resolve at {count} seats");
        }
    }
}

#[cfg_attr(test, test)]
pub(crate) fn audit() {
    let mut db = practice::catalog_db(&[]);
    if let Some(path) = std::env::var_os("MTGB_SA_FOUR_PLAN") {
        let mut report = std::io::BufWriter::new(
            std::fs::File::create(std::env::var_os("MTGB_SA_FOUR_REPORT").unwrap()).unwrap(),
        );
        for line in std::fs::read_to_string(path).unwrap().lines() {
            let row: Value = serde_json::from_str(line).unwrap();
            let result =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| probe(&mut db, &row)));
            let mut evidence = match result {
                Ok(Ok(v)) => v,
                Ok(Err(s)) => json!({"pending":s}),
                Err(e) => {
                    let error = e
                        .downcast_ref::<String>()
                        .map(String::as_str)
                        .or_else(|| e.downcast_ref::<&str>().copied())
                        .unwrap_or("unknown");
                    json!({"panic":error})
                }
            };
            evidence["name"] = row["name"].clone();
            if let Some(seats) = row.get("seats") { evidence["seats"] = seats.clone(); }
            writeln!(report, "{evidence}").unwrap();
        }
        report.flush().unwrap();
    }
    for (n, test) in [
        ("lethal", ai_lethal as fn(&mut CardDb)),
        ("effects", effects),
        ("activated_targets", activated_targets),
        ("votes", votes),
        ("simultaneous", simultaneous),
        ("combat", combat),
        ("ownership", ownership),
        ("target_choice", target_choice),
        ("multiple_claims", multiple_claims),
    ] {
        eprintln!("FOUR {n}");
        test(&mut db);
    }
}

// These check who was affected, beyond the per-card play and menu probes.
mod multiplayer_effects {
    use super::*;
    use mtg_engine::{card::CounterKind, DevOp, Step};
    #[test]
    fn per_seat_token_recipients() {
        let mut db = practice::catalog_db(&[]);
        for (name, expected) in [
            ("Awaken the Erstwhile", [0, 1, 2, 3]),
            ("March of Souls", [0, 1, 2, 3]),
            ("Oversimplify", [0, 1, 1, 1]),
            ("Hour of Need", [0, 1, 0, 1]),
        ] {
            let seats: Vec<_> = (0..4).map(|i| {
                let mut hand = vec!["Forest"; i];
                if i == 2 { hand.insert(0, name); }
                json!({"hand":hand, "battlefield":vec!["Runeclaw Bear";i], "library":vec!["Island";10]})
            }).collect();
            let mut g = table(&mut db, json!(seats));
            fund(&mut g, C);
            if name == "Hour of Need" {
                let tgts = [1, 3].iter().map(|&p| Target::Object(*g.battlefield.iter()
                    .find(|&&id| g.obj(id).controller == PlayerId(p)).unwrap())).collect();
                let mut choices = mtg_engine::decision::Choices::default();
                choices.targets = vec![tgts];
                g.submit(C, Action::Cast {card:g.player(C).hand[0], choices}).unwrap();
            } else {
                play(&mut g);
            }
            advance(&mut g, |s| priority(s) && s.stack.is_empty());
            for (i, count) in expected.into_iter().enumerate() {
                let made: Vec<_> = g.battlefield.iter().map(|&id| g.obj(id))
                    .filter(|obj| obj.token && obj.controller == PlayerId(i as _)).collect();
                assert_eq!(made.len(), count, "{name}, seat {i}");
                if name == "Oversimplify" && count > 0 {
                    assert_eq!(made[0].counters.get(&CounterKind::P1P1).copied(), Some(2 * i as i32));
                }
            }
        }
    }

    fn board(n: &str) -> (Game, ObjectId) {
        let mut db = practice::catalog_db(&[]);
        let g = table(
            &mut db,
            json!([seat(),seat(),{"life":40,"hand":["Forest"],"library":["Forest","Island","Memnite"],"battlefield":[n,"Runeclaw Bear","Island"]},seat()]),
        );
        let id = *g
            .battlefield
            .iter()
            .find(|&&id| g.obj(id).card.name == n)
            .unwrap();
        (g, id)
    }
    fn activate(g: &mut Game, id: ObjectId, who: Option<PlayerId>) {
        fund(g, C);
        let a=g.legal_actions_of_card(C,id).into_iter().find(|a|matches!(a,Action::Activate{index:0, choices:c,..} if who.is_none() || c.targets.iter().flatten().copied().eq([Target::Player(who.unwrap())]))).expect("legal ability");
        g.submit(C, a).unwrap();
        settle(g).unwrap();
    }
    #[test]
    fn sacrifice_drains_only_opponents() {
        let (mut g, id) = board("Jarad, Golgari Lich Lord");
        activate(&mut g, id, None);
        assert_eq!(
            g.players.iter().map(|p| p.life).collect::<Vec<_>>(),
            [38, 38, 40, 38]
        );
    }
    #[test]
    fn mana_for_every_player() {
        let (mut g, id) = board("Yurlok of Scorch Thrash");
        let a = g
            .legal_mana_actions(C, &|s| s == id)
            .into_iter()
            .next()
            .unwrap();
        g.submit(C, a).unwrap();
        settle(&mut g).unwrap();
        for p in &g.players {
            assert_eq!(p.pool.counts(), [0, 0, 1, 1, 1, 0]);
        }
    }
    #[test]
    fn transfer_control_keeps_the_owner() {
        let (g, id) = board("Jinxed Idol");
        for who in [0, 1, 3] {
            let mut h = g.clone();
            activate(&mut h, id, Some(PlayerId(who)));
            assert_eq!(h.obj(id).controller, PlayerId(who));
            assert_eq!(h.obj(id).owner, C);
        }
    }
    #[test]
    fn exile_only_from_the_selected_library() {
        let (g, id) = board("Dimensional Infiltrator");
        for who in [0, 1, 3] {
            let mut h = g.clone();
            activate(&mut h, id, Some(PlayerId(who)));
            for p in &h.players {
                assert_eq!(p.exile.len(), usize::from(p.id == PlayerId(who)));
            }
        }
    }
    #[test]
    fn corrupted_checks_each_opponent_independently() {
        let (mut g, _) = board("Ixhel, Scion of Atraxa");
        for (seat, n) in [(0, 3), (1, 2), (3, 5)] {
            g.dev(DevOp::PlayerCounters {
                player: PlayerId(seat),
                kind: CounterKind::Named("POISON".into()),
                delta: n,
            })
            .unwrap();
        }
        for _ in 0..64 {
            if g.step == Step::End
                && g.stack.is_empty()
                && matches!(g.pending(), Decision::Priority { .. })
            {
                assert_eq!(
                    g.players.iter().map(|p| p.exile.len()).collect::<Vec<_>>(),
                    [1, 0, 0, 1]
                );
                return;
            }
            let (p, a) = mtg_engine::scenario::default_answer(&g).unwrap();
            g.submit(p, a).unwrap();
        }
        panic!("no end step");
    }

    #[test]
    fn goad_one_creature_per_opponent() {
        let mut db = practice::catalog_db(&[]);
        let n = "Frenzied Gorespawn";
        let mut g = table(
            &mut db,
            json!([seat(),seat(),{"hand":[n],"library":["Forest","Island"]},seat()]),
        );
        fund(&mut g, C);
        g.submit(C, Action::cast(g.player(C).hand[0], vec![]))
            .unwrap();
        advance(&mut g, |s| priority(s) && s.stack.is_empty());
        for p in [PlayerId(0), PlayerId(1), PlayerId(3)] {
            let count = g
                .battlefield
                .iter()
                .filter(|&&id| g.obj(id).controller == p && g.must_attack(id))
                .count();
            assert_eq!(count, 1, "seat {p:?}");
        }
    }
}
