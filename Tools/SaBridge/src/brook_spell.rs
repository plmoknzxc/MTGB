//! Real spell casts with independently checked AI and client choices.
use super::*;
#[path = "brook_extra_cost.rs"]
mod extra_cost;
use mtg_engine::card::{CounterKind, Keyword};
use mtg_engine::Step;
const BEAR: &str = "Runeclaw Bear";
const FOE: &str = "Rumbling Baloth";
const ROCK: &str = "Memnite";
const FLY: &str = "Wind Drake";
fn name(r: &Value) -> &str {
    r["name"].as_str().unwrap()
}
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .expect(n)
}
fn count(g: &Game, z: &[ObjectId], n: &str) -> usize {
    z.iter().filter(|&&id| g.obj(id).card.name == n).count()
}
fn stats(g: &Game, id: ObjectId) -> (i32, i32) {
    let v = g.card_view(id);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn kw(g: &Game, id: ObjectId, k: Keyword) -> bool {
    g.card_view(id).keywords.contains(&k)
}
fn submit(g: &mut Game, a: Action) {
    g.submit(g.pending().player().unwrap(), a.clone())
        .unwrap_or_else(|e| panic!("{a:?} {e:?}"));
}
fn until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..250 {
        if done(g) {
            return;
        }
        let (_, a) = mtg_engine::scenario::default_answer(g).unwrap();
        submit(g, a);
    }
    panic!("stalled {:?}", g.pending())
}
fn settled(s: &Game) -> bool {
    s.stack.is_empty()
        && s.cast_window().is_none()
        && matches!(s.pending(), Decision::Priority { .. })
}
fn settle(g: &mut Game) {
    until(g, settled)
}
fn next(g: &Game) -> Game {
    let mut h = g.clone();
    until(&mut h, |s| {
        s.turn > g.turn && s.step == Step::Main1 && settled(s)
    });
    h
}

pub(super) fn prepare(g: &mut Game, r: &Value) {
    let n = name(r);
    let tap = |g: &mut Game, x: &str| {
        let id = find(g, x);
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
    };

    use std::sync::Arc;
    previous(g, r);
    match n {
        "Mobilize" | "Vitalize" => {
            tap(g, BEAR);
            tap(g, FLY);
            tap(g, FOE)
        }
        "Alarum" | "Sudden Spinnerets" => tap(g, BEAR),
        "Burden of Greed" => {
            tap(g, ROCK);
            tap(g, "Bone Saw")
        }
        "Awaken the Sleeper" | "Resistance Reunited" => {
            let target = if n == "Awaken the Sleeper" {
                tap(g, FOE);
                find(g, FOE)
            } else {
                find(g, FLY)
            };
            let id = find(g, "Bone Saw");
            Arc::make_mut(&mut g.objects[id.0 as usize]).attached_to = Some(target);
        }
        "Temporary Insanity" | "Brackish Blunder" | "Blind with Anger" | "Pack's Betrayal" => {
            tap(g, FOE)
        }
        "Conduct Electricity" => {
            let id = find(g, BEAR);
            Arc::make_mut(&mut g.objects[id.0 as usize]).token = true;
        }
        "Wibbly-wobbly, Timey-wimey" => {
            let id = find(g, "Calciderm");
            Arc::make_mut(&mut g.objects[id.0 as usize])
                .counters
                .insert(CounterKind::Named("TIME".into()), 3);
        }
        _ => (),
    }
}
fn walker(r: &Value) {
    let n = name(r);
    let search = match n {
        "Chandra's Outburst" => "Chandra, Bold Pyromancer",
        "Tezzeret's Betrayal" => "Tezzeret, Master of Metal",
        _ => return,
    };
    // Only the name and zone are relevant. This fixture is not a playable printing.
    let mut db = practice::catalog_db(&[]);
    if db.script_text(search).is_none() {
        db.add_custom_card(&format!(
            "Name:{search}\nTypes:Legendary Planeswalker\nLoyalty:4"
        ));
    }
    for zone in ["library", "graveyard"] {
        let mut fx = r["fixture"].clone();
        fx["players"][0][zone] = json!([search, "Forest"]);
        let mut g =
            mtg_engine::scenario::build(&mut db, &serde_json::from_value(fx).unwrap()).unwrap();
        let source = g.player(A).hand[0];
        let target = if n == "Chandra's Outburst" {
            Target::Player(B)
        } else {
            Target::Object(find(&g, FOE))
        };
        submit(&mut g, Action::cast(source, vec![target]));
        for _ in 0..10 {
            if settled(&g) {
                break;
            }
            let decision = match g.pending() {
                Decision::PickCards { options, .. } => {
                    let pick = *options
                        .iter()
                        .find(|&&id| g.obj(id).card.name == search)
                        .unwrap();
                    Action::PickCards { cards: vec![pick] }
                }
                Decision::PickOptions { .. } => Action::PickOptions { picks: vec![0] },
                _ => Action::Pass,
            };
            submit(&mut g, decision)
        }
        assert!(settled(&g));
        assert_eq!(
            count(&g, &g.player(A).hand, search),
            1,
            "{search} from {zone}"
        );
    }
}
fn forecast(mut g: Game) {
    let source = g.player(A).hand[0];
    let actions = |s: &Game| {
        s.legal_actions_of_card(A, source)
            .into_iter()
            .filter(|a| matches!(a, Action::Activate { .. }))
            .collect::<Vec<_>>()
    };
    assert!(actions(&g).is_empty());
    until(&mut g, |s| {
        s.active == B && s.step == Step::Upkeep && settled(s)
    });
    assert!(actions(&g).is_empty());
    until(&mut g, |s| {
        s.active == A && s.step == Step::Upkeep && settled(s)
    });
    assert_eq!(actions(&g).len(), 3);
    let mut poor = g.clone();
    for id in poor.battlefield.clone().into_iter().take(5) {
        std::sync::Arc::make_mut(&mut poor.objects[id.0 as usize]).tapped = true;
    }
    assert!(actions(&poor).is_empty());
    let ability = practice::bot(&g, A);
    let Action::Activate {
        source: used,
        choices,
        ..
    } = &ability
    else {
        panic!("forecast {ability:?}")
    };
    assert_eq!(source, *used);
    let Target::Object(target) = choices.targets[0][0] else {
        panic!("graveyard target")
    };
    assert!(g.player(A).graveyard.contains(&target));
    let creature = g.obj(target).card.name.clone();
    submit(&mut g, ability);
    assert!(g.player(A).hand.contains(&source));
    assert_eq!(
        g.battlefield.iter().filter(|&&id| g.obj(id).tapped).count(),
        6
    );
    settle(&mut g);
    assert_eq!(count(&g, &g.battlefield, &creature), 1);
    assert_eq!(g.player(A).graveyard.len(), 2);
    // Restore the mana budget to distinguish once-per-turn from insufficient mana.
    let mut rich = g.clone();
    for id in rich.battlefield.clone() {
        std::sync::Arc::make_mut(&mut rich.objects[id.0 as usize]).tapped = false;
    }
    assert!(actions(&rich).is_empty());
    let turn = g.turn;
    until(&mut g, |s| {
        s.turn > turn && s.active == A && s.step == Step::Upkeep && settled(s)
    });
    assert_eq!(actions(&g).len(), 2);
}
fn previous(g: &mut Game, r: &Value) {
    match name(r) {
        "Reverse Polarity" => {
            let rod = find(g, "Rod of Ruin");
            let a=g.legal_actions_of_card(A,rod).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets==[vec![Target::Player(A)]])).unwrap();
            submit(g, a);
            settle(g);
            assert_eq!(g.player(A).life, 39);
        }
        "Surge of Brilliance" => {
            let a = g
                .legal_actions_of_card(A, g.player(A).graveyard[0])
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..} if choices.flashback))
                .unwrap();
            submit(g, a);
            settle(g);
            assert_eq!(g.player(A).hand.len(), 2);
        }
        "Take Heart" => {
            let attackers = [BEAR, FLY]
                .map(|x| (find(g, x), Target::Player(B)))
                .to_vec();
            until(g, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            submit(g, Action::DeclareAttackers { attackers });
            settle(g)
        }
        _ => (),
    }
}
pub(super) fn check(mut g: Game, r: &Value) {
    prepare(&mut g, r);
    let id = g.player(A).hand[0];
    let ai = practice::bot(&g, A);
    assert!(
        matches!(ai,Action::Cast{card,..}if card==id),
        "AI {} {ai:?}",
        name(r)
    );
    submit(&mut g, ai);
    for _ in 0..160 {
        if settled(&g) {
            assert!(!g.player(A).hand.contains(&id));
            return;
        }
        let who = g.pending().player().unwrap();
        let a = if g.cast_window().is_none() && matches!(g.pending(), Decision::Priority { .. }) {
            Action::Pass
        } else {
            practice::bot(&g, who)
        };
        submit(&mut g, a)
    }
    panic!("AI stalled {:?}", g.pending());
}

fn variant(r: &Value, setup: impl FnOnce(&mut Value)) -> Game {
    let mut fx = r["fixture"].clone();
    setup(&mut fx["players"]);
    mtg_engine::scenario::build(
        &mut practice::catalog_db(&[]),
        &serde_json::from_value(fx).unwrap(),
    )
    .unwrap()
}

fn splice(r: &Value) {
    let vortex = name(r) == "Consuming Vortex";
    let mut h = variant(r, |v| {
        v[0]["hand"] = json!(["Desperate Ritual", name(r)]);
        v[0]["battlefield"] = if vortex {
            json!(["Mountain", "Island", "Forest", "Forest", "Forest", "Forest"])
        } else {
            json!(["Mountain", "Mountain", "Mountain", "Island"])
        };
    });
    let host = h.player(A).hand[0];
    let extra = h.player(A).hand[1];
    let mut cast = Action::cast(host, vec![]);
    assert_eq!(practice::splice_pool(&h, A, &cast), [extra]);
    let low = variant(r, |v| {
        v[0]["hand"] = json!(["Desperate Ritual", name(r)]);
        v[0]["battlefield"] = if vortex {
            json!(["Mountain", "Island", "Forest", "Forest", "Forest"])
        } else {
            json!(["Mountain", "Island", "Island"])
        };
    });
    let short = Action::cast(low.player(A).hand[0], vec![]);
    assert!(low.check_action(A, &short).is_ok());
    assert!(practice::splice_pool(&low, A, &short).is_empty());
    let Action::Cast { choices, .. } = &mut cast else {
        unreachable!()
    };
    choices.splice.push(extra);
    choices.targets.push(vec![Target::Object(find(&h, FOE))]);
    let mountains: Vec<_> = h
        .battlefield
        .iter()
        .copied()
        .filter(|&id| h.obj(id).card.name == "Mountain")
        .collect();
    if !vortex {
        choices.cost_picks = vec![mountains[1..].to_vec()];
        let mut bad = cast.clone();
        if let Action::Cast { choices, .. } = &mut bad {
            choices.cost_picks[0][1] = find(&h, "Island");
        }
        assert!(h.check_action(A, &bad).is_err());
    }
    submit(&mut h, cast);
    if !vortex {
        assert!(h.battlefield.contains(&mountains[0]));
        assert_eq!(count(&h, &h.player(A).graveyard, "Mountain"), 2);
    }
    settle(&mut h);
    assert_eq!(h.player(A).hand, [extra]);
    assert_eq!(count(&h, &h.player(A).graveyard, "Desperate Ritual"), 1);
    let opp = h.player(B);
    assert_eq!(
        count(&h, if vortex { &opp.hand } else { &opp.graveyard }, FOE),
        1
    );
}

pub(super) fn activate(g: Game, r: &Value, f: &mut Vec<Value>, a: &[Value]) {
    extra_cost::check(r);
    walker(r);
    if matches!(name(r), "Consuming Vortex" | "Torrent of Stone") {
        splice(r);
    }
    if name(r) == "Proclamation of Rebirth" {
        forecast(g.clone());
    }
    if name(r) == "Creative Outburst" {
        let mut h = g.clone();
        let id = h.player(A).hand[0];
        let ability = h
            .legal_actions_of_card(A, id)
            .into_iter()
            .find(|a| matches!(a, Action::Activate { .. }))
            .unwrap();
        submit(&mut h, ability);
        assert_eq!(count(&h, &h.player(A).graveyard, name(r)), 1);
        settle(&mut h);
        assert!(h.battlefield.iter().any(|&id| h.obj(id).controller == A
            && h.obj(id).token
            && h.obj(id).card.name == "Treasure Token"
            && h.characteristics(id)
                .types
                .has(mtg_engine::card::CardType::Artifact)));
    }
    if name(r) == "Artistic Refusal" {
        let mut h = variant(r, |v| {
            v[0]["battlefield"] =
                json!(["Island", "Island", "Island", "Island", "Island", "Island"]);
            v[1]["hand"] = json!(["Shock"]);
            v[1]["battlefield"] = json!(["Mountain"]);
        });
        submit(&mut h, Action::Pass);
        let shock = h.player(B).hand[0];
        submit(&mut h, Action::cast(shock, vec![Target::Player(A)]));
        until(&mut h, |s| {
            matches!(s.pending(), Decision::Priority { player: A, .. })
        });
        let id = h.player(A).hand[0];
        let cast = h
            .legal_actions_of_card(A, id)
            .into_iter()
            .find(|a| matches!(a,Action::Cast{choices,..}if choices.modes==[0]))
            .unwrap();
        submit(&mut h, cast);
        settle(&mut h);
        assert_eq!(
            (h.player(A).life, count(&h, &h.player(B).graveyard, "Shock")),
            (40, 1)
        );
    }
    if matches!(
        name(r),
        "Walk the Aeons"
            | "A Little Chat"
            | "Burn Trail"
            | "Barkshell Blessing"
            | "Cerebral Confiscation"
            | "Charge the Sanctum"
            | "Collision Course"
            | "Pharika's Libation"
            | "Slagstorm"
            | "Brush with Death"
            | "Mystic Speculation"
            | "Searing Touch"
            | "Verdant Touch"
            | "Coastal Discovery"
            | "Mizzium Skin"
            | "Stirring Address"
            | "Weapon Surge"
            | "Train of Thought"
            | "Vacuumelt"
    ) {
        let mut alt = r.clone();
        alt["second"] = json!(true);
        super::super::wave_tests::client(g, &alt, f, a);
    }
}
pub(super) fn pick(g: &Game, r: &Value, m: &practice::Menu, s: &Selection) -> Option<usize> {
    let n = name(r);
    let pos = |k: &str| m.choices.iter().position(|c| c.key == k);
    let label = |k: &str| m.choices.iter().position(|c| c.label == k);
    let mode = s.cast_path.as_ref().is_some_and(|p| p.modes.is_none());

    let second = r["second"] == true;
    if matches!(n, "Barkshell Blessing" | "Burn Trail")
        && matches!(g.pending(), Decision::PickTargets { .. })
    {
        return if n == "Burn Trail" {
            pos("player:2")
        } else {
            pos(&format!("card:{}", find(g, "Grizzly Bears").0 + 1))
        };
    }
    if !s.cards.is_empty() && n == "Blood for Bones" && s.payment.is_none() {
        return pos("confirm-cards");
    }
    if let Some(path) = &s.cast_path {
        if m.kind == "InputSelectTargets" {
            let num = match n {
                "Aerial Formation" | "Ajani's Presence" | "Blinding Flare" | "Renewing Touch" => 2,
                "Proclamation of Rebirth" => 3,
                _ => 1,
            };
            if path.current.len() >= num {
                return pos("ok");
            }
            let desired = match n {
                "Aerial Formation" | "Ajani's Presence" => {
                    if path.current.is_empty() {
                        BEAR
                    } else {
                        FLY
                    }
                }
                "Blinding Flare" => {
                    if path.current.is_empty() {
                        FOE
                    } else {
                        FLY
                    }
                }
                "Conduct Electricity" if !path.groups.is_empty() => BEAR,
                "Charge the Sanctum" => BEAR,
                _ => FOE,
            };
            for &id in &g.battlefield {
                if g.obj(id).card.name == desired {
                    if let Some(j) = pos(&format!("card:{}", id.0 + 1)) {
                        return Some(j);
                    }
                }
            }
            if let Some(j) = m.choices.iter().position(|c| c.key.starts_with("card:")) {
                return Some(j);
            }
        }
    }
    if second
        && (s.hand_menu.is_some()
            || mode
                && matches!(
                    n,
                    "Cerebral Confiscation"
                        | "Charge the Sanctum"
                        | "Collision Course"
                        | "Pharika's Libation"
                        | "Slagstorm"
                ))
        || mode && n == "Artistic Refusal"
    {
        return pos("choice:1");
    }
    if matches!(n, "Vacuumelt" | "Train of Thought") {
        if matches!(g.pending(), Decision::PickTargets { .. }) {
            return pos(&format!("card:{}", find(g, FLY).0 + 1));
        }
        if let Some(j) = label(if second { "1" } else { "0" }) {
            return Some(j);
        }
    }
    if n == "Chill Haunting" {
        if let Some(j) = label("X = 2") {
            return Some(j);
        }
    }
    if s.hand_menu.is_some() {
        return m.choices.iter().position(|c|matches!(c.answer,Answer::Aim(_,false)|Answer::AimAmount(_)|Answer::CastPath(_))||matches!(&c.answer,Answer::Submit(Action::Cast{choices,..}) if choices.alt.is_none()&&choices.optional_costs.is_empty()&&!choices.kicked));
    }

    if n == "Ransack" && matches!(g.pending(), Decision::Arrange { .. }) {
        let pile = usize::from(s.piles[1].len() < 2);
        return m
            .choices
            .iter()
            .position(|c| matches!(c.answer,Answer::Arrange(_,to) if to==pile));
    }
    if matches!(
        n,
        "Cerebral Download" | "Mystic Speculation" | "Ugin's Insight" | "Pack's Betrayal"
    ) {
        if let Some(j) = m
            .choices
            .iter()
            .position(|c| matches!(c.answer, Answer::Arrange(_, 1)))
        {
            return Some(j);
        }
    }
    if matches!(n, "Quiet Speculation" | "Walk the Aeons") {
        if let Some(j) = pos("player:1") {
            return Some(j);
        }
    }
    if let Some(j) = pos("player:2") {
        return Some(j);
    }
    let target = match n {
        "Aerial Formation"
        | "Ajani's Influence"
        | "Ajani's Presence"
        | "Alarum"
        | "Barkshell Blessing"
        | "Boomerang Basics"
        | "Charge the Sanctum"
        | "Mizzium Skin"
        | "Resistance Reunited"
        | "Stirring Address"
        | "Sudden Spinnerets"
        | "Take Heart"
        | "Unexpected Fangs"
        | "View from Above"
        | "Weapon Surge"
        | "Wild Ride"
        | "Nightmare Void"
        | "Cerebral Confiscation"
        | "Stinging Vitriol" => BEAR,
        "Pinion Feast" | "Crash Landing" | "Blood for Bones" => FLY,
        "Animate Land" | "Verdant Touch" | "Coastal Discovery" => "Forest",
        "Shreds of Sanity" => "Shivan Dragon",
        "Thermokarst" => "Snow-Covered Forest",
        "Topple the Statue" | "Splinter" => ROCK,
        "Chill Haunting" => FOE,
        _ => FOE,
    };
    let size = match n {
        "Aerial Formation"
        | "Ajani's Presence"
        | "Blinding Flare"
        | "Another Chance"
        | "Unseal the Necropolis"
        | "Bond of Insight"
        | "New Generation's Technique"
        | "Renewing Touch"
        | "Through the Forest Gate"
        | "United Battlefront"
        | "Chill Haunting" => 2,
        "Proclamation of Rebirth" | "Quiet Speculation" | "Scour" | "Splinter" => 3,
        "Barkshell Blessing" | "Burn Trail" if s.payment.is_some() => 2,
        "Walk the Aeons" if s.payment.is_some() => 3,
        "Set Adrift" => 5,
        _ => 1,
    };
    if !s.new_targets.is_empty()
        || !s.cards.is_empty()
        || m.choices
            .iter()
            .any(|c| matches!(c.answer, Answer::Toggle(_) | Answer::PickNewTarget(_)))
    {
        if s.cards.len() + s.new_targets.len() < size {
            for preferred in [true, false] {
                if let Some(j) = m.choices.iter().position(|c| match c.answer {
                    Answer::Toggle(id) => {
                        !s.cards.contains(&id) && (!preferred || g.obj(id).card.name == target)
                    }
                    Answer::PickNewTarget(t) => {
                        !s.new_targets.contains(&t)
                            && (!preferred
                                || matches!(t,Target::Object(id) if g.obj(id).card.name==target))
                    }
                    _ => false,
                }) {
                    return Some(j);
                }
            }
        } else if let Some(j) = pos("ok") {
            return Some(j);
        }
    }
    if let Some(j) = g
        .battlefield
        .iter()
        .chain(g.player(A).graveyard.iter())
        .filter(|&&id| g.obj(id).card.name == target)
        .find_map(|id| pos(&format!("card:{}", id.0 + 1)))
    {
        return Some(j);
    }
    if let Some(j) = pos("yes") {
        return Some(j);
    }
    None
}
pub(super) fn resolved(g: &Game, r: &Value) {
    let n = name(r);
    let p = g.player(A);
    let b = g.player(B);
    let field = |x| count(g, &g.battlefield, x);
    let yard = |x| count(g, &p.graveyard, x);
    let foe = |x| count(g, &b.graveyard, x);
    let hand = |x| count(g, &p.hand, x);
    let back = |x| count(g, &b.hand, x);
    let ex = |x| count(g, &b.exile, x);
    let obj = |x| g.obj(find(g, x));
    let pt = |x| stats(g, find(g, x));
    let buff = |x, k| kw(g, find(g, x), k);
    let draw = |num| assert_eq!((p.hand.len(), p.library.len()), (num, 20 - num));
    let card = |id: ObjectId| g.obj(id).card.name.as_str();
    let delayed = || {
        assert!(p.hand.is_empty());
        let h = next(g);
        assert_eq!((h.player(A).hand.len(), h.player(A).library.len()), (1, 19));
    };

    let second = r["second"] == true;

    let copies = if matches!(n, "Bond of Insight" | "Shreds of Sanity") {
        count(g, &p.exile, n)
    } else if n == "View from Above"
        || second
            && matches!(
                n,
                "Walk the Aeons"
                    | "Brush with Death"
                    | "Mystic Speculation"
                    | "Searing Touch"
                    | "Verdant Touch"
            )
    {
        hand(n)
    } else {
        yard(n)
    };
    assert_eq!(
        copies,
        if n == "Take Inventory" { 3 } else { 1 },
        "source {n}"
    );
    let top = |z: &[ObjectId], i: usize| card(z[z.len() - i]);
    let ring = || assert_eq!(g.seat_markers(A).ring_bearer, Some(find(g, BEAR)));
    let anthem = "Glorious Anthem";
    let crow = "Storm Crow";
    let tokens = |x: &str| {
        g.battlefield
            .iter()
            .filter(|&&id| g.obj(id).token && card(id) == x)
            .count()
    };
    match n {
        "A Little Chat" if second => {
            draw(2);
            assert_eq!(yard(BEAR), 1);
            assert_eq!(hand(crow) + hand(BEAR), 1);
            assert_eq!(hand(FLY) + hand("Island"), 1)
        }
        "A Little Chat" => {
            draw(1);
            assert_eq!(hand(crow) + hand(BEAR), 1)
        }
        "Abzan Advantage" => assert_eq!((foe(anthem), pt(BEAR)), (1, (3, 3))),
        "Aerial Formation" | "Ajani's Presence" => {
            let k = if n == "Aerial Formation" {
                Keyword::Flying
            } else {
                Keyword::Indestructible
            };
            assert_eq!((pt(BEAR), pt(FLY)), ((3, 3), (3, 3)));
            assert!(buff(BEAR, k.clone()));
        }
        "Ajani's Influence" => {
            assert_eq!(obj(BEAR).counters.get(&CounterKind::P1P1), Some(&2));
            assert_eq!((pt(BEAR), hand(anthem)), ((4, 4), 1));
        }
        "Alarum" => assert_eq!((obj(BEAR).tapped, pt(BEAR)), (false, (3, 5))),
        "Altar of Bone" => assert_eq!((yard(BEAR), p.hand.len(), p.library.len()), (1, 1, 19)),
        "Animate Land" => {
            assert_eq!(pt("Forest"), (3, 3));
            let h = next(g);
            assert!(h.card_view(find(&h, "Forest")).power.is_none())
        }
        "Another Chance" => assert_eq!((hand(BEAR), hand(FLY), p.library.len()), (1, 1, 18)),
        "Arcane Omens" => assert_eq!((b.hand.len(), b.graveyard.len()), (0, 5)),
        "Archangel's Light" => assert_eq!((p.life, p.library.len()), (44, 22)),
        "Arrester's Admonition" => {
            assert_eq!(back(FOE), 1);
            draw(1)
        }
        "Artistic Refusal" => {
            assert_eq!(
                (p.hand.len(), p.library.len(), p.graveyard.len()),
                (1, 18, 2)
            );
            assert!(obj(BEAR).tapped && obj(FLY).tapped)
        }
        "Assemble the Team" => draw(1),
        "Awaken the Sleeper" | "Temporary Insanity" | "Blind with Anger" | "Pack's Betrayal" => {
            assert_eq!(
                (
                    obj(FOE).controller,
                    obj(FOE).tapped,
                    buff(FOE, Keyword::Haste)
                ),
                (A, false, true)
            );
            if n == "Awaken the Sleeper" {
                assert_eq!(foe("Bone Saw"), 1)
            }
            if n == "Pack's Betrayal" {
                assert_eq!(top(&p.library, 1), FLY)
            }
            let h = next(g);
            assert_eq!(h.obj(find(&h, FOE)).controller, B)
        }
        "Barkshell Blessing" => {
            assert_eq!(pt(BEAR), (4, 4));
            assert_eq!(pt("Grizzly Bears"), if second { (4, 4) } else { (2, 2) });
            assert_eq!(
                (obj(BEAR).tapped, obj("Grizzly Bears").tapped),
                (second, second)
            )
        }
        "Betrayer's Bargain" => assert_eq!(ex(FOE), 1),
        "Blinding Flare" => assert!(buff(FOE, Keyword::CantBlock) && buff(FLY, Keyword::CantBlock)),
        "Blood for Bones" => assert_eq!((field(FLY), hand(BEAR)), (1, 1)),
        "Board the Weatherlight" => assert_eq!(hand(ROCK), 1),
        "Bond of Insight" => assert_eq!(
            (
                p.library.len(),
                b.library.len(),
                hand("Shock"),
                hand("Divination")
            ),
            (16, 11, 1, 1)
        ),
        "Boomerang Basics" => assert_eq!((hand(BEAR), hand(crow)), (1, 1)),
        "Brackish Blunder" => {
            assert_eq!((back(FOE), tokens("Map Token")), (1, 1));
            assert_eq!(obj("Map Token").controller, A);
            assert!(g
                .characteristics(find(g, "Map Token"))
                .types
                .has(mtg_engine::card::CardType::Artifact));
        }
        "Brush with Death" => assert_eq!((p.life, b.life), (42, 38)),
        "Burden of Greed" => assert_eq!(b.life, 38),
        "Burn Trail" => {
            assert_eq!(b.life, if second { 34 } else { 37 });
            assert_eq!(
                (obj("Hill Giant").tapped, obj("Shivan Dragon").tapped),
                (second, second)
            )
        }
        "Transporter Malfunction" => assert_eq!(b.life, 37),
        "Cerebral Confiscation" if second => assert_eq!((foe(BEAR), b.hand.len()), (1, 2)),
        "Cerebral Confiscation" => assert_eq!(b.hand.len(), 1),
        "Cerebral Download" => assert_eq!(
            (yard(BEAR), yard(crow), p.hand.len(), p.library.len()),
            (1, 1, 3, 15)
        ),
        "Chandra's Outburst" => assert_eq!((b.life, yard("Jace, Memory Adept")), (36, 1)),
        "Charge the Sanctum" if second => {
            assert_eq!((pt(BEAR), buff(BEAR, Keyword::FirstStrike)), ((5, 3), true))
        }
        "Charge the Sanctum" => assert_eq!((pt(BEAR), pt(FLY)), ((4, 2), (4, 2))),
        "Chill Haunting" => assert_eq!((pt(FOE), p.exile.len()), ((2, 2), 2)),
        "Coastal Discovery" => {
            draw(2);
            if second {
                assert_eq!(pt("Forest"), (4, 4));
                assert!(buff("Forest", Keyword::Haste))
            }
        }
        "Collision Course" if second => assert_eq!(foe(ROCK), 1),
        "Collision Course" => assert_eq!(obj(FOE).damage, 2),
        "Compleat Devotion" => {
            assert_eq!(pt("Bilious Skulldweller"), (3, 3));
            draw(1)
        }
        "Conduct Electricity" => assert_eq!((foe(FOE), field(BEAR)), (1, 0)),
        "Consuming Vortex" => assert_eq!(back(FOE), 1),
        "Crash Landing" => assert_eq!((buff(FLY, Keyword::Flying), obj(FLY).damage), (false, 1)),
        "Creative Outburst" => {
            assert_eq!(b.life, 35);
            draw(1)
        }
        "Mizzium Skin" | "Stirring Address" | "Weapon Surge" => {
            let pt2 = match n {
                "Mizzium Skin" => (2, 3),
                "Stirring Address" => (4, 4),
                _ => (3, 2),
            };
            assert_eq!(
                (pt(BEAR), pt(FLY)),
                (pt2, if second { pt2 } else { (2, 2) })
            );
            if n != "Stirring Address" {
                let k = if n == "Mizzium Skin" {
                    Keyword::Hexproof
                } else {
                    Keyword::FirstStrike
                };
                assert!(buff(BEAR, k.clone()));
                assert_eq!(buff(FLY, k), second);
            }
        }
        "Mobilize" | "Vitalize" => {
            assert!(!obj(BEAR).tapped && !obj(FLY).tapped && obj(FOE).tapped)
        }
        "Multiversal Incursion" => assert_eq!((tokens(BEAR), tokens(FLY), tokens(FOE)), (1, 1, 0)),
        "Mystic Speculation" => assert_eq!(top(&p.library, 1), "Island"),
        "Nagging Thoughts" => {
            assert_eq!((hand(crow) + hand(BEAR), yard(crow) + yard(BEAR)), (1, 1))
        }
        "New Generation's Technique" | "Through the Forest Gate" => {
            assert_eq!((p.library.len(), g.battlefield.len()), (18, 13));
            if n == "Through the Forest Gate" {
                assert_eq!(p.life, 48)
            }
        }
        "Nightmare Void" => assert_eq!(foe(BEAR), 1),
        "Now for Wrath, Now for Ruin!" => {
            assert_eq!(pt(BEAR), (3, 3));
            assert!(buff(BEAR, Keyword::Vigilance));
            ring()
        }
        "Olivia's Midnight Ambush" | "Tragic Trajectory" => assert_eq!(pt(FOE), (2, 2)),
        "Ominous Harvest" => assert_eq!((b.life, b.hand.len()), (39, 4)),
        "Peer Past the Veil" => assert_eq!(
            (
                yard("Thunderous Wrath"),
                yard("Shivan Dragon"),
                p.hand.len()
            ),
            (1, 1, 2)
        ),
        "Peppersmoke" => {
            assert_eq!(pt(FOE), (3, 3));
            draw(1)
        }
        "Pharika's Libation" => assert_eq!(foe(if second { anthem } else { FOE }), 1),
        "Pinion Feast" => assert_eq!((foe(FLY), pt(BEAR)), (1, (4, 4))),
        "Proclamation of Rebirth" => assert_eq!(
            (field(ROCK), field("Ornithopter"), field("Llanowar Elves")),
            (1, 1, 1)
        ),
        "Quiet Speculation" => assert_eq!(
            (
                yard("Think Twice"),
                yard("Bestial Incursion"),
                yard("Otherworldly Gaze")
            ),
            (1, 1, 1)
        ),
        "Ranger's Firebrand" => {
            assert_eq!(b.life, 38);
            ring()
        }
        "Ransack" => assert_eq!(
            (top(&b.library, 1), card(b.library[1]), card(b.library[0])),
            ("Swamp", "Forest", "Mountain")
        ),
        "Renewing Touch" => assert_eq!((p.library.len(), yard(BEAR), yard(FLY)), (22, 0, 0)),
        "Resistance Reunited" => assert_eq!(
            (pt(BEAR), buff(FLY, Keyword::Indestructible)),
            ((4, 4), true)
        ),
        "Reverse Polarity" => assert_eq!(p.life, 41),
        "Scour" | "Splinter" => assert_eq!(ex(if n == "Scour" { anthem } else { ROCK }), 4),
        "Searing Touch" => assert_eq!(b.life, 39),
        "Set Adrift" => assert_eq!((top(&b.library, 1), p.exile.len()), (FOE, 5)),
        "Shreds of Sanity" => assert_eq!(
            (hand("Shock"), hand("Divination"), yard("Shivan Dragon")),
            (1, 1, 1)
        ),
        "Slagstorm" if second => assert_eq!((p.life, b.life), (37, 37)),
        "Slagstorm" => assert_eq!(obj(FOE).damage, 3),
        "Splinter's Technique" => draw(1),
        "Stinging Vitriol" => assert_eq!((b.life, foe(BEAR)), (38, 1)),
        "Sudden Spinnerets" => assert_eq!(
            (pt(BEAR), buff(BEAR, Keyword::Reach), obj(BEAR).tapped),
            ((3, 5), true, false)
        ),
        "Surge of Brilliance" => draw(2),
        "Take Heart" => assert_eq!((pt(BEAR), p.life), ((4, 4), 42)),
        "Take Inventory" => draw(3),
        "Tezzeret's Betrayal" => assert_eq!((foe(FOE), yard("Jace, Memory Adept")), (1, 1)),
        "The Black Breath" => {
            assert_eq!(pt(FOE), (3, 3));
            ring()
        }
        "Thermokarst" => assert_eq!((p.life, foe("Snow-Covered Forest")), (41, 1)),
        "Thraben Exorcism" => assert_eq!(ex(anthem), 1),
        "Thunderous Wrath" => assert_eq!(b.life, 35),
        "Topple the Statue" => {
            assert_eq!(foe(ROCK), 1);
            draw(1)
        }
        "Torrent of Stone" => assert_eq!(foe(FOE), 1),
        "Touch of Death" => {
            assert_eq!((p.life, b.life), (41, 39));
            delayed()
        }
        "Train of Thought" => draw(if second { 2 } else { 1 }),
        "Ugin's Insight" => {
            draw(3);
            assert_eq!(hand(FLY), 1)
        }
        "Unexpected Fangs" => {
            assert_eq!(obj(BEAR).counters.get(&CounterKind::P1P1), Some(&1));
            assert_eq!(
                obj(BEAR)
                    .counters
                    .get(&CounterKind::Named("LIFELINK".into())),
                Some(&1)
            );
            assert_eq!((pt(BEAR), buff(BEAR, Keyword::Lifelink)), ((3, 3), true));
        }
        "United Battlefront" => assert_eq!((field("Bone Saw"), field("Mind Stone")), (1, 1)),
        "Unseal the Necropolis" => assert_eq!(
            (hand(FLY), hand(BEAR), b.library.len(), p.library.len()),
            (1, 1, 12, 17)
        ),
        "Vacuumelt" => assert_eq!((back(FOE), back(FLY)), (1, usize::from(second))),
        "Verdant Touch" => {
            assert_eq!(pt("Forest"), (2, 2));
            let h = next(g);
            assert_eq!(stats(&h, find(&h, "Forest")), (2, 2))
        }
        "View from Above" => assert!(buff(BEAR, Keyword::Flying)),
        "Walk the Aeons" => {
            assert_eq!(next(g).active, A);
            assert_eq!(yard("Island"), if second { 3 } else { 0 })
        }
        "Wibbly-wobbly, Timey-wimey" => {
            draw(1);
            assert_eq!(
                obj("Calciderm")
                    .counters
                    .get(&CounterKind::Named("TIME".into())),
                Some(&4)
            )
        }
        "Wild Ride" => assert_eq!((pt(BEAR), buff(BEAR, Keyword::Haste)), ((5, 2), true)),
        "Words of Wisdom" => {
            draw(2);
            assert_eq!(b.hand.len(), 4)
        }

        _ => panic!("missing {n}"),
    }
}
