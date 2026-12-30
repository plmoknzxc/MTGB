//! Offline paired scenarios. Keep the candidate intact, then replay with one
//! ability removed. Never load control definitions into a duel worker.
use mtg_engine::{scenario, Action, CardDb, Decision, Game, ObjectId, PlayerId, Step, Target};
use serde::Deserialize;
use serde_json::json;
use std::{
    collections::BTreeMap,
    panic::{catch_unwind, AssertUnwindSafe},
};
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const FLOOR: &str = "Probe Ground";
const AIR: &str = "Probe Air";
const BIG: &str = "Probe Giant";

#[derive(Deserialize)]
struct Case {
    name: String,
    script: String,
    effect: String,
    remove: usize,
    #[serde(default)]
    hits: i32,
    #[serde(default)]
    factor: i32,
    #[serde(default)]
    ability: Option<Ability>,
}

#[derive(Deserialize)]
struct Ability {
    lands: Vec<String>,
    tap: bool,
    delta: [i32; 4], // life, cards, power, toughness from printed text
    entry: bool,
}
type Check = Result<(), &'static str>;
fn expect(ok: bool, reason: &'static str) -> Check {
    if ok {
        Ok(())
    } else {
        Err(reason)
    }
}

fn advance(g: &mut Game, stop: impl Fn(&Game) -> bool) -> Check {
    for _ in 0..40 {
        if stop(g) {
            return Ok(());
        }
        if !g.stack.is_empty() {
            return Err("other_trigger");
        }
        let (who, action) = match g.pending() {
            Decision::Priority { player } => (player, Action::Pass),
            Decision::Allocate {
                player,
                purpose: mtg_engine::decision::Purpose::CombatDamage,
                suggested,
                ..
            } => (player, Action::Allocate { amounts: suggested }),
            _ => return Err("other_decision"),
        };
        g.submit(who, action).map_err(|_| "pass_rejected")?;
    }
    Err("step_limit")
}

fn check(db: &mut CardDb, t: &Case, on: bool) -> Check {
    if let Some(spec) = &t.ability {
        return ability(db, t, spec, on);
    }
    let spec = serde_json::from_value(json!({"name":t.name,"players":[
        {"battlefield":[t.name],"hand":[FLOOR],"library":[FLOOR,FLOOR]},
        {"battlefield":[FLOOR,AIR,BIG],"library":[FLOOR,FLOOR]}],
        "start":{"turn":3,"active":0,"phase":"main1"}}))
    .unwrap();
    let mut g = scenario::build(db, &spec).map_err(|_| "fixture")?;
    let id = |n: &str| {
        g.battlefield
            .iter()
            .copied()
            .find(|&i| g.obj(i).def.name == n)
            .ok_or("missing_body")
    };
    let (body, ground, air, big) = (id(&t.name)?, id(FLOOR)?, id(AIR)?, id(BIG)?);
    let view = g.card_view(body);
    let key = t.effect.replace(' ', "");
    expect(
        view.keywords.iter().any(|k| format!("{k:?}") == key) == on,
        "keyword_state",
    )?;
    match t.effect.as_str() {
        "Flying" => {
            expect(g.can_block(air, body), "air_block")?;
            expect(g.can_block(ground, body) != on, "ground_block")
        }
        "Reach" => {
            expect(g.can_block(body, ground), "ground_defense")?;
            expect(g.can_block(body, air) == on, "air_defense")
        }
        "Haste" => {
            expect(g.attack_candidates().contains(&body), "normal_attack")?;
            std::sync::Arc::make_mut(&mut g.objects[body.0 as usize]).controlled_since = 3;
            expect(
                g.summoning_sick_for_abilities(body) != on,
                "summoning_sickness",
            )?;
            expect(
                g.attack_candidates().contains(&body) == on,
                "immediate_attack",
            )
        }
        "Defender" => expect(
            g.attack_candidates().contains(&body) != on,
            "defender_attack",
        ),
        _ => fight(g, body, air, big, t, on),
    }
}

fn fight(mut g: Game, body: ObjectId, air: ObjectId, big: ObjectId, t: &Case, on: bool) -> Check {
    let effect = t.effect.as_str();
    advance(&mut g, |g| {
        matches!(g.pending(), Decision::DeclareAttackers { player: A, .. })
    })?;
    g.submit(
        A,
        Action::DeclareAttackers {
            attackers: vec![(body, Target::Player(B))],
        },
    )
    .map_err(|_| "attack_rejected")?;
    if effect == "Vigilance" {
        return expect(g.obj(body).tapped != on, "tap_attacker");
    }
    advance(&mut g, |g| {
        matches!(g.pending(), Decision::DeclareBlockers { player: B, .. })
    })?;
    let power = g.card_view(body).power.ok_or("power")?;
    let declare = |ids: &[ObjectId]| Action::DeclareBlockers {
        blocks: ids.iter().map(|&id| (id, body)).collect(),
    };
    if effect == "Menace" {
        expect(
            g.clone().submit(B, declare(&[air])).is_ok() != on,
            "single_block",
        )?;
        return expect(g.submit(B, declare(&[air, big])).is_ok(), "double_block");
    }
    expect((1..=9).contains(&power), "power_range")?;
    let blocker = match effect {
        "Trample" if power == 1 => return Err("no_excess_damage"),
        "Trample" | "First Strike" | "Indestructible" => Some(air),
        "Deathtouch" => Some(big),
        "Double Strike" | "Lifelink" => None,
        _ => return Err("unsupported"),
    };
    let before = [g.player(A).life, g.player(B).life];
    g.submit(B, declare(blocker.as_slice()))
        .map_err(|_| "block_rejected")?;
    advance(&mut g, |g| g.step == Step::Main2)?;
    let alive = |id| g.battlefield.contains(&id);
    match effect {
        "Trample" => expect(
            !alive(air)
                && before[1] - g.player(B).life
                    == if on {
                        (power * t.hits - 1) * t.factor
                    } else {
                        0
                    },
            "excess_damage",
        ),
        "First Strike" | "Indestructible" => expect(!alive(air) && alive(body) == on, "survival"),
        "Deathtouch" => expect(alive(big) != on, "lethal_damage"),
        "Double Strike" => expect(
            before[1] - g.player(B).life == power * if on { 2 } else { 1 },
            "double_damage",
        ),
        "Lifelink" => {
            let dealt = before[1] - g.player(B).life;
            expect(
                dealt > 0 && g.player(A).life - before[0] == if on { dealt * t.factor } else { 0 },
                "life_change",
            )
        }
        _ => Err("unsupported"),
    }
}

fn resolve(g: &mut Game) -> Check {
    for _ in 0..2 {
        let Decision::Priority { player } = g.pending() else {
            return Err("other_decision");
        };
        g.submit(player, Action::Pass)
            .map_err(|_| "pass_rejected")?;
    }
    Ok(())
}

fn ability(db: &mut CardDb, t: &Case, s: &Ability, on: bool) -> Check {
    let mut field = s.lands.clone();
    let mut hand = vec![];
    if s.entry {
        hand.push(&t.name)
    } else {
        field.push(t.name.clone())
    }
    let spec = serde_json::from_value(json!({"name":t.name,"players":[
        {"hand":hand,"battlefield":field,"library":vec![FLOOR;12]},
        {"library":[FLOOR,FLOOR]}],"start":{"turn":3,"active":0,"phase":"main1"}}))
    .unwrap();
    let mut g = scenario::build(db, &spec).map_err(|_| "fixture")?;
    let find = |g: &Game| {
        g.battlefield
            .iter()
            .copied()
            .find(|&i| g.obj(i).def.name == t.name)
            .ok_or("missing_body")
    };
    let action = if s.entry {
        Action::cast(g.player(A).hand[0], vec![])
    } else {
        let id = find(&g)?;
        let mut acts = g
            .legal_actions_of_card(A, id)
            .into_iter()
            .filter(|a| matches!(a, Action::Activate { .. }));
        if !on {
            return expect(acts.next().is_none(), "unexpected_activation");
        }
        let act = acts.next().ok_or("no_activation")?;
        expect(acts.next().is_none(), "multiple_actions")?;
        if s.tap {
            let mut tapped = g.clone();
            std::sync::Arc::make_mut(&mut tapped.objects[id.0 as usize]).tapped = true;
            expect(tapped.check_action(A, &act).is_err(), "paid_while_tapped")?;
        }
        act
    };
    let lands: Vec<_> = g
        .battlefield
        .iter()
        .copied()
        .filter(|&id| g.obj(id).def.name != t.name)
        .collect();
    expect(lands.len() == s.lands.len(), "unexpected_board")?;
    if let Some(&land) = lands.first() {
        let mut poor = g.clone();
        std::sync::Arc::make_mut(&mut poor.objects[land.0 as usize]).tapped = true;
        expect(poor.check_action(A, &action).is_err(), "short_payment")?;
    }
    let pt = |g: &Game, id| {
        let v = g.card_view(id);
        [v.power.unwrap_or(0), v.toughness.unwrap_or(0)]
    };
    let before = if s.entry { [0, 0] } else { pt(&g, find(&g)?) };
    g.submit(A, action).map_err(|_| "action_rejected")?;
    expect(
        g.stack.len() == 1 && lands.iter().all(|&id| g.obj(id).tapped),
        "payment_or_stack",
    )?;
    if s.entry {
        resolve(&mut g)?
    }
    let id = find(&g)?;
    if !s.entry {
        expect(
            g.obj(id).tapped == s.tap && pt(&g, id) == before,
            "activation_cost",
        )?;
    }
    expect(
        g.player(A).life == 20 && g.player(A).hand.is_empty() && g.player(A).library.len() == 12,
        "early_effect",
    )?;
    if !on {
        return expect(
            g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }),
            "unexpected_trigger",
        );
    }
    expect(
        g.stack.len() == 1 && g.stack[0].source == id,
        "ability_stack",
    )?;
    resolve(&mut g)?;
    let [life, draw, power, toughness] = s.delta;
    expect(
        g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }),
        "other_trigger",
    )?;
    expect(
        g.player(A).life == 20 + life
            && g.player(B).life == 20
            && g.player(A).hand.len() == draw as usize
            && g.player(A).library.len() + draw as usize == 12
            && g.player(B).hand.is_empty(),
        "life_or_draw",
    )?;
    if power != 0 || toughness != 0 {
        expect(
            pt(&g, find(&g)?) == [before[0] + power, before[1] + toughness],
            "modified_stats",
        )?;
        for _ in 0..48 {
            if g.active == B && g.step == Step::Main1 {
                return expect(pt(&g, find(&g)?) == before, "expired_stats");
            }
            if !g.stack.is_empty()
                || !matches!(
                    g.pending(),
                    Decision::Priority { .. }
                        | Decision::DeclareAttackers { .. }
                        | Decision::DeclareBlockers { .. }
                )
            {
                return Err("other_decision");
            }
            let (player, action) = scenario::default_answer(&g).ok_or("phase")?;
            g.submit(player, action).map_err(|_| "phase")?;
        }
        return Err("cleanup_timeout");
    }
    Ok(())
}

fn main() {
    let (cases, tokens): (Vec<Case>, BTreeMap<String, String>) =
        serde_json::from_reader(std::io::stdin().lock()).unwrap();
    let make_db = || {
        let mut db = CardDb::from_texts([
            "Name:Probe Ground\nManaCost:1\nTypes:Creature Bear\nPT:1/1",
            "Name:Probe Air\nManaCost:1\nTypes:Creature Bird\nPT:99/1\nK:Flying",
            "Name:Probe Giant\nManaCost:1\nTypes:Creature Giant\nPT:1/99\nK:Flying",
            "Name:Plains\nManaCost:no cost\nTypes:Basic Land Plains",
            "Name:Island\nManaCost:no cost\nTypes:Basic Land Island",
            "Name:Swamp\nManaCost:no cost\nTypes:Basic Land Swamp",
            "Name:Mountain\nManaCost:no cost\nTypes:Basic Land Mountain",
            "Name:Forest\nManaCost:no cost\nTypes:Basic Land Forest",
        ]);
        for (key, text) in &tokens {
            db.add_token_script(key, text);
        }
        db
    };
    let mut db = make_db();
    for t in cases {
        let result = catch_unwind(AssertUnwindSafe(|| {
            let mut lines = t.script.lines().collect::<Vec<_>>();
            let removed = lines.remove(t.remove);
            if t.ability.is_none() {
                assert_eq!(removed, format!("K:{}", t.effect));
            }
            db.add_custom_card(&t.script);
            if let Err(e) = check(&mut db, &t, true) {
                return format!("original/{e}");
            }
            db.add_custom_card(&lines.join("\n"));
            match check(&mut db, &t, false) {
                Ok(()) => "paired".to_owned(),
                Err(e) => format!("control/{e}"),
            }
        }))
        .unwrap_or_else(|_| {
            db = make_db();
            "panic".to_owned()
        });
        println!(
            "{}",
            json!({"name":t.name,"effect":t.effect,"result":result})
        );
    }
}
