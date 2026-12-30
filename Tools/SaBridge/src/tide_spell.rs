//! Real spell casts with independently checked AI and client choices.
use super::*;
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
    match n {
        "Tenacity" | "To Arms!" => {
            tap(g, BEAR);
            tap(g, FLY);
            tap(g, FOE)
        }
        "Broadcast Takeover" => {
            tap(g, ROCK);
            tap(g, "Mind Stone")
        }
        "Gift of Growth" | "Cerulean Wisps" | "Savor the Moment" => tap(g, BEAR),
        "Spreading Insurrection" => tap(g, FOE),
        "Blastfire Bolt" => {
            let id = find(g, "Bone Saw");
            let target = find(g, FOE);
            std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).attached_to = Some(target);
        }
        "Brand" => {
            let id = find(g, BEAR);
            std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).controller = B;
        }
        "Majestic Genesis" => g.seat.commanders.push((A, find(g, BEAR))),
        "Wake the Reflections" => {
            let id = find(g, BEAR);
            std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).token = true;
        }
        "Contentious Plan"
        | "Hazardous Conditions"
        | "Spread the Sickness"
        | "Steady Progress"
        | "Volt Charge"
        | "Wanderer's Strike" => {
            let id = find(g, BEAR);
            std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
                .counters
                .insert(CounterKind::P1P1, 1);
        }
        "Grip of the Roil" | "Lock and Load" => {
            let id = g.player(A).hand[1];
            submit(g, Action::cast(id, vec![Target::Player(B)]));
            settle(g);
        }
        _ => (),
    }
}
pub(super) fn check(mut g: Game, r: &Value) {
    prepare(&mut g, r);
    let id = g.player(A).hand[0];
    let ai = practice::bot(&g, A);
    assert!(
        matches!(ai,Action::Cast{card,..}if card==id)
            || matches!(ai,Action::Activate{source,..}if source==id),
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

// These choices depend on a different library, prior spell or response window.
fn alternate(g: &Game, r: &Value) {
    let n = name(r);
    match n {
        "Adventure Awaits" => {
            let mut h = variant(r, |v| {
                v[0]["library"] =
                    json!(["Forest", "Forest", "Forest", "Forest", "Forest", BEAR, "Island"])
            });
            let id = h.player(A).hand[0];
            submit(&mut h, Action::cast(id, vec![]));
            settle(&mut h);
            assert_eq!(
                (
                    count(&h, &h.player(A).hand, BEAR),
                    h.player(A).library.len()
                ),
                (1, 6)
            );
        }
        "You Find the Villains' Lair" => {
            let mut h = variant(r, |v| {
                v[1]["hand"] = json!(["Shock"]);
                v[1]["battlefield"] = json!(["Mountain"]);
            });
            submit(&mut h, Action::Pass);
            let shock = h.player(B).hand[0];
            submit(&mut h, Action::cast(shock, vec![Target::Player(A)]));
            until(&mut h, |s| {
                matches!(s.pending(), Decision::Priority { player: A, .. })
            });
            let source = h.player(A).hand[0];
            let counter = h
                .legal_actions_of_card(A, source)
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..} if choices.modes==[0]))
                .unwrap();
            submit(&mut h, counter);
            settle(&mut h);
            assert_eq!(
                (
                    count(&h, &h.player(A).graveyard, n),
                    count(&h, &h.player(B).graveyard, "Shock"),
                    h.player(A).life
                ),
                (1, 1, 40)
            );
        }
        "Pyromatics" | "Gigadrowse" | "Spreading Insurrection" => {
            let mut h = if n == "Spreading Insurrection" {
                let mut h = variant(r, |v| v[0]["hand"] = json!([n, ROCK]));
                let id = h.player(A).hand[1];
                submit(&mut h, Action::cast(id, vec![]));
                settle(&mut h);
                h
            } else {
                g.clone()
            };
            let id = h.player(A).hand[0];
            let target = find(&h, FOE);
            let mut spell = Action::cast(id, vec![Target::Object(target)]);
            if n != "Spreading Insurrection" {
                if let Action::Cast { choices, .. } = &mut spell {
                    choices.times = 1
                }
            }
            submit(&mut h, spell);
            until(&mut h, |s| {
                matches!(s.pending(), Decision::PickTargets { .. })
            });
            let other = if n == "Pyromatics" {
                Target::Player(B)
            } else {
                Target::Object(find(&h, FLY))
            };
            submit(
                &mut h,
                Action::PickTargets {
                    targets: vec![other],
                },
            );
            settle(&mut h);
            match n {
                "Pyromatics" => assert_eq!((h.player(B).life, h.obj(target).damage), (39, 1)),
                "Gigadrowse" => assert!(h.obj(target).tapped && h.obj(find(&h, FLY)).tapped),
                _ => {
                    assert_eq!(
                        (h.obj(target).controller, h.obj(find(&h, FLY)).controller),
                        (A, A)
                    );
                    let later = next(&h);
                    assert_eq!(
                        (
                            later.obj(target).controller,
                            later.obj(find(&later, FLY)).controller
                        ),
                        (B, B)
                    );
                }
            }
        }
        _ => (),
    }
}

pub(super) fn activate(g: Game, r: &Value, f: &mut Vec<Value>, a: &[Value]) {
    alternate(&g, r);
    if name(r) == "Light 'Em Up" {
        // Casualty must keep the selected target when asking for a sacrifice.
        let mut alt = r.clone();
        alt["second"] = json!(true);
        super::super::wave_tests::client(g.clone(), &alt, f, a);
    }
    if matches!(
        name(r),
        "Blustersquall"
            | "Gigadrowse"
            | "Pyromatics"
            | "Earthen Arms"
            | "Fantastic Elasticity"
            | "Gift of Growth"
            | "Grip of the Roil"
            | "Grow from the Ashes"
            | "Hurly-Burly"
            | "Mind Rake"
            | "Mire's Malice"
            | "Part the Waterveil"
            | "Shredded Sails"
            | "Whispers of the Muse"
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
    if r["second"] == true
        && (s.hand_menu.is_some() && n != "Shredded Sails"
            || mode && matches!(n, "Hurly-Burly" | "Shredded Sails" | "Fantastic Elasticity"))
        || mode && n == "You Find the Villains' Lair"
    {
        return pos("choice:1");
    }
    if matches!(n, "Gigadrowse" | "Pyromatics") {
        if matches!(g.pending(), Decision::PickTargets { .. }) {
            let id = find(g, if n == "Gigadrowse" { FLY } else { FOE });
            return pos(&format!("card:{}", id.0 + 1));
        }
        if let Some(j) = label(if r["second"] == true { "1" } else { "0" }) {
            return Some(j);
        }
    }
    if s.hand_menu.is_some() {
        return m.choices.iter().position(|c|matches!(c.answer,Answer::Aim(_,false)|Answer::AimAmount(_)|Answer::CastPath(_))||matches!(&c.answer,Answer::Submit(Action::Cast{choices,..}) if choices.alt.is_none()&&choices.optional_costs.is_empty()&&!choices.kicked));
    }
    if matches!(n, "Killing Glare" | "Disembowel" | "Bonfire of the Damned") {
        if let Some(j) = label(if n == "Bonfire of the Damned" {
            "2"
        } else {
            "4"
        }) {
            return Some(j);
        }
    }
    if n == "Addle" {
        if let Some(j) = m.choices.iter().position(|c| c.label.contains("绿")) {
            return Some(j);
        }
    }
    if matches!(
        n,
        "Contingency Plan" | "Skywhaler's Shot" | "Pile On" | "Boing!"
    ) {
        if let Some(j) = m
            .choices
            .iter()
            .position(|c| matches!(c.answer, Answer::Arrange(_, 1)))
        {
            return Some(j);
        }
    }
    if n == "Decorum Dissertation" {
        if let Some(j) = pos("player:1") {
            return Some(j);
        }
    }
    if let Some(j) = pos("player:2") {
        return Some(j);
    }
    let target = match n {
        "Aphotic Wisps"
        | "Bombadil's Song"
        | "Cerulean Wisps"
        | "Distemper of the Blood"
        | "Earthen Arms"
        | "Gift of Growth"
        | "Lightning Blow"
        | "Might of the Old Ways"
        | "Phalanx Tactics"
        | "Sigil Blessing"
        | "Heartfire"
        | "Merciless Resolve"
        | "Aphetto Dredging" => BEAR,
        "Grow Extra Arms" => "Giant Spider",
        "Cryoclasm" => "Plains",
        "Forced Landing" | "Snakeform" => FLY,
        "Shredded Sails" => "Bone Saw",
        "Long-Term Plans" => "Storm Crow",
        "Wrench Mind" => ROCK,
        _ => FOE,
    };
    let size = match n {
        "Deploy the Gatewatch"
        | "Jarad's Orders"
        | "Kruphix's Insight"
        | "Final Parting"
        | "Mythos of Brokkos"
        | "Aphetto Dredging"
        | "Majestic Genesis"
        | "Mind Rake" => 2,
        "Grow from the Ashes" if r["second"] == true => 2,
        "Foresight" | "Pile On" => 3,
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
        .filter(|&&id| {
            g.obj(id).card.name == target && (n != "Cryoclasm" || g.obj(id).controller == B)
        })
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
    let x = if matches!(
        n,
        "Decorum Dissertation"
            | "Germination Practicum"
            | "Part the Waterveil"
            | "Fantastic Elasticity"
    ) {
        count(g, &p.exile, n)
    } else if second && n == "Whispers of the Muse" {
        hand(n)
    } else {
        yard(n)
    };
    assert_eq!(
        x,
        if n == "Frantic Inventory" { 3 } else { 1 },
        "source {n}"
    );
    let top = |v: &[ObjectId], j: usize| card(v[v.len() - j]);
    let ring = || {
        let m = g.seat_markers(A);
        assert_eq!((m.ring_level, m.ring_bearer), (1, Some(find(g, BEAR))))
    };
    let taps = || {
        g.battlefield
            .iter()
            .filter(|&&id| g.obj(id).controller == A && g.obj(id).tapped)
            .count()
    };
    let counters = |x| {
        obj(x)
            .counters
            .get(&CounterKind::P1P1)
            .copied()
            .unwrap_or(0)
    };
    let buff_group = |x| {
        for u in [BEAR, FLY] {
            assert_eq!(pt(u), x)
        }
        assert_eq!(pt(FOE), (4, 4))
    };
    if matches!(n, "Earthen Arms" | "Mire's Malice" | "Part the Waterveil") {
        let lands: Vec<_> = g
            .battlefield
            .iter()
            .copied()
            .filter(|&id| g.is_creature(id) && g.obj(id).controller == A && card(id) != BEAR)
            .collect();
        assert_eq!(lands.len(), second as usize);
        if second {
            let x = match n {
                "Earthen Arms" => 4,
                "Part the Waterveil" => 6,
                _ => 3,
            };
            let id = lands[0];
            assert_eq!(stats(g, id), (x, x));
            assert!(kw(g, id, Keyword::Haste));
            assert_eq!(g.obj(id).counters.get(&CounterKind::P1P1), Some(&x));
        }
    }
    match n {
        "Addle" | "Down for Repairs" | "Blackmail" => assert_eq!(
            (
                b.hand.len(),
                b.graveyard.len(),
                foe(FOE) + foe(BEAR),
                back("Forest")
            ),
            (2, 1, 1, 1)
        ),
        "Adventure Awaits" => {
            draw(1);
            assert_eq!((hand("Storm Crow"), top(&p.library, 1)), (1, "Forest"))
        }
        "Afterlife Insurance" => {
            draw(1);
            assert!(buff(BEAR, Keyword::Afterlife(1)) && !buff(FOE, Keyword::Afterlife(1)));
            assert!(!kw(&next(g), find(g, BEAR), Keyword::Afterlife(1)))
        }
        "Amnesia" => assert_eq!(
            (foe(FOE), foe(BEAR), back("Forest"), b.hand.len()),
            (1, 1, 1, 1)
        ),
        "Animal Magnetism" => assert_eq!(
            (
                field(BEAR) + field("Storm Crow") + field(FLY),
                p.graveyard.len(),
                p.library.len()
            ),
            (1, 5, 15)
        ),
        "Aphetto Dredging" => assert_eq!((hand(BEAR), hand("Grizzly Bears"), yard(FLY)), (1, 1, 1)),
        "Aphotic Wisps" | "Cerulean Wisps" => {
            draw(1);
            let black = n == "Aphotic Wisps";
            assert_eq!(buff(BEAR, Keyword::Fear), black);
            assert!(!obj(BEAR).tapped);
            use mtg_engine::mana::Color;
            assert_eq!(
                g.characteristics(find(g, BEAR)).colors,
                [if black { Color::B } else { Color::U }]
            )
        }
        "Battle of Wolf 359" => assert_eq!((pt(FOE), yard(BEAR), pt(ROCK)), ((2, 2), 1, (1, 1))),
        "Birthday Escape" => {
            draw(1);
            ring()
        }
        "Bitter Ordeal" => assert_eq!((b.library.len(), b.exile.len()), (14, 1)),
        "Blastfire Bolt" => assert_eq!((foe(FOE), foe("Bone Saw")), (1, 1)),
        "Blessed Wine" => {
            assert_eq!(p.life, 41);
            delayed()
        }
        "Blustersquall" => assert_eq!((obj(FOE).tapped, obj(BEAR).tapped), (true, second)),
        "Boing!" => assert_eq!(
            (
                back(FOE),
                field(FOE),
                card(p.library[0]),
                card(p.library[1]),
                top(&p.library, 1)
            ),
            (1, 0, BEAR, "Storm Crow", FLY)
        ),
        "Bombadil's Song" => {
            assert!(buff(BEAR, Keyword::Hexproof));
            assert_eq!(pt(BEAR), (3, 3));
            ring()
        }
        "Bond of Flourishing" => {
            draw(1);
            assert_eq!(
                (p.life, hand("Storm Crow"), top(&p.library, 1)),
                (43, 1, "Island")
            )
        }
        "Bonfire of the Damned" => assert_eq!(
            (b.life, foe(BEAR), obj(FOE).damage, yard(BEAR)),
            (38, 1, 2, 0)
        ),
        "Brand" => assert_eq!((obj(BEAR).controller, obj(FOE).controller), (A, B)),
        "Broadcast Takeover" | "Spreading Insurrection" => {
            let h = next(g);
            for &u in if n == "Broadcast Takeover" {
                assert_eq!(obj(FOE).controller, B);
                &[ROCK, "Mind Stone"][..]
            } else {
                &[FOE][..]
            } {
                assert_eq!(obj(u).controller, A);
                assert!(!obj(u).tapped && buff(u, Keyword::Haste));
                let id = find(&h, u);
                assert_eq!(h.obj(id).controller, B);
                assert!(!kw(&h, id, Keyword::Haste));
            }
        }
        "Channeled Dragonfire" => assert_eq!(b.life, 38),
        "Chill of the Grave" | "Grip of the Roil" => {
            draw(1);
            let id = find(g, FOE);
            assert!(obj(FOE).tapped && next(g).obj(id).tapped);
            if n == "Chill of the Grave" {
                assert_eq!(taps(), 2)
            } else {
                assert_eq!(taps(), if second { 3 } else { 4 })
            }
        }
        "Chronostutter" | "Isolation at Orthanc" => {
            assert_eq!((field(FOE), top(&b.library, 2)), (0, FOE))
        }
        "Claim the Precious" => {
            assert_eq!(foe(FOE), 1);
            ring()
        }
        "Clear the Mind" | "Learn from the Past" => {
            draw(1);
            assert_eq!(
                (
                    b.graveyard.len(),
                    b.library.len(),
                    count(g, &b.library, BEAR)
                ),
                (0, 18, 1)
            )
        }
        "Clutch of the Undercity" => assert_eq!((back(FOE), b.life), (1, 37)),
        "Combustion Technique" => assert_eq!((ex(FOE), foe(FOE)), (1, 0)),
        "Contentious Plan"
        | "Steady Progress"
        | "Spread the Sickness"
        | "Volt Charge"
        | "Wanderer's Strike" => {
            assert_eq!((counters(BEAR), pt(BEAR)), (2, (4, 4)));
            match n {
                "Spread the Sickness" => assert_eq!(foe(FOE), 1),
                "Wanderer's Strike" => assert_eq!(ex(FOE), 1),
                "Volt Charge" => assert_eq!(b.life, 37),
                _ => draw(1),
            }
        }
        "Contingency Plan" => assert_eq!(
            (p.graveyard.len(), p.library.len(), yard("Storm Crow")),
            (6, 15, 1)
        ),
        "Cruel Bargain" => {
            draw(4);
            assert_eq!(p.life, 19)
        }
        "Cryoclasm" => assert_eq!((foe("Plains"), b.life), (1, 37)),
        "Dampen Thought" => assert_eq!((b.graveyard.len(), b.library.len()), (4, 11)),
        "Decorum Dissertation" => {
            draw(2);
            assert_eq!(p.life, 38)
        }
        "Deluge of Doom" => assert_eq!(pt(FOE), (1, 1)),
        "Demogorgon's Clutches" => assert_eq!(
            (b.hand.len(), b.graveyard.len(), b.library.len(), b.life),
            (1, 4, 13, 38)
        ),
        "Demon Bolt" | "Disembowel" | "Killing Glare" | "Ghastly Demise" => assert_eq!(foe(FOE), 1),
        "Deploy the Gatewatch" => assert_eq!(
            (
                field("Jace, Memory Adept"),
                field("Garruk, Caller of Beasts"),
                p.library.len()
            ),
            (1, 1, 18)
        ),
        "Distemper of the Blood" => {
            assert_eq!(pt(BEAR), (4, 4));
            assert!(buff(BEAR, Keyword::Trample))
        }
        "Donatello's Technique" | "Lock and Load" => draw(2),
        "Dramatic Entrance" => assert_eq!((field("Colossal Dreadmaw"), p.hand.len()), (1, 0)),
        "Eagle Vision" | "Frantic Inventory" => draw(3),
        "Earthen Arms" => assert_eq!(counters(BEAR), 2),
        "Empty City Ruse" => {
            let mut h = next(g);
            let mut combat = false;
            for _ in 0..40 {
                if h.step == Step::Main2 || h.step == Step::End {
                    break;
                }
                combat |= matches!(h.step, Step::BeginCombat | Step::DeclareAttackers);
                let a = mtg_engine::scenario::default_answer(&h).unwrap().1;
                submit(&mut h, a)
            }
            assert!(!combat && matches!(h.step, Step::Main2 | Step::End))
        }
        "Enduring Ideal" => assert_eq!((field("Glorious Anthem"), p.library.len()), (1, 19)),
        "Erode" => {
            assert_eq!((foe(FOE), b.library.len()), (1, 14));
            assert!(g
                .battlefield
                .iter()
                .any(|&id| g.obj(id).controller == B && g.obj(id).tapped))
        }
        "Escape Detection" => {
            draw(1);
            assert_eq!(back(FOE), 1)
        }
        "Eternal Dominion" => {
            assert_eq!(b.library.len(), 14);
            assert!(g
                .battlefield
                .iter()
                .any(|&id| g.obj(id).controller == A && g.obj(id).owner == B))
        }
        "Everdream" | "Obsessive Search" => draw(1),
        "Exterminate!" => assert_eq!((foe(FOE), b.life), (1, 37)),
        "Eye Spy" => assert_eq!((foe("Forest"), b.library.len()), (1, 14)),
        "Fantastic Elasticity" => assert_eq!(
            (back(FOE), hand("Shock")),
            if second { (0, 1) } else { (1, 0) }
        ),
        "Farideh's Fireball" => {
            assert_eq!((foe(FOE), b.life), (1, 38));
            assert!(matches!(p.life, 38 | 40))
        }
        "Feast of Succession" => assert_eq!((g.monarch(), yard(BEAR), foe(FOE)), (Some(A), 1, 1)),
        "Final Parting" | "Jarad's Orders" => {
            assert_eq!(
                (p.hand.len(), p.library.len(), p.graveyard.len()),
                (1, 18, 2)
            );
            if n == "Jarad's Orders" {
                assert_eq!(hand("Storm Crow") + hand(BEAR) + hand(FLY), 1);
                assert_eq!(yard("Storm Crow") + yard(BEAR) + yard(FLY), 1)
            }
        }
        "Fire Prophecy" => {
            assert_eq!((p.hand.len(), p.library.len()), (1, 20));
            assert_eq!(
                (obj(FOE).damage, card(p.library[0]), hand("Storm Crow")),
                (3, "Shivan Dragon", 1)
            )
        }
        "Forced Landing" => assert_eq!((field(FLY), card(b.library[0])), (0, FLY)),
        "Foresight" => {
            assert_eq!((p.exile.len(), p.library.len(), p.hand.len()), (3, 17, 0));
            let h = next(g);
            assert_eq!((h.player(A).hand.len(), h.player(A).library.len()), (1, 16))
        }
        "Germination Practicum" => {
            buff_group((4, 4));
            assert_eq!((counters(BEAR), counters(FLY)), (2, 2))
        }

        "Giant's Ire" => {
            draw(1);
            assert_eq!(b.life, 36)
        }
        "Gift of Growth" => {
            assert!(!obj(BEAR).tapped);
            assert_eq!(pt(BEAR), if second { (6, 6) } else { (4, 4) })
        }
        "Gigadrowse" => assert_eq!((obj(FOE).tapped, obj(FLY).tapped), (true, second)),
        "Grow Extra Arms" => assert_eq!((pt("Giant Spider"), taps()), ((6, 8), 1)),
        "Grow from the Ashes" => {
            let k = if second { 2 } else { 1 };
            assert_eq!((p.library.len(), g.battlefield.len()), (20 - k, 11 + k));
            assert!(g
                .battlefield
                .iter()
                .rev()
                .take(k)
                .all(|&id| !g.obj(id).tapped))
        }
        "Hazardous Conditions" => assert_eq!((pt(FOE), pt(BEAR)), ((2, 2), (3, 3))),
        "Heartfire" => assert_eq!((yard(BEAR), b.life), (1, 36)),
        "Hurly-Burly" => assert_eq!(
            (obj(FOE).damage, obj(FLY).damage),
            if second { (0, 1) } else { (1, 0) }
        ),
        "Joraga Invocation" => {
            buff_group((5, 5));
            assert!(buff(BEAR, Keyword::MustBeBlocked) && buff(FLY, Keyword::MustBeBlocked))
        }
        "Kruphix's Insight" => assert_eq!(
            (hand("Glorious Anthem"), p.library.len(), p.graveyard.len()),
            (2, 14, 5)
        ),
        "Light 'Em Up" if second => {
            assert_eq!((yard(BEAR), foe(FOE)), (1, 1));
        }
        "Light 'Em Up" => assert_eq!((obj(FOE).damage, field(BEAR)), (2, 1)),
        "Lightning Blow" => {
            assert!(buff(BEAR, Keyword::FirstStrike));
            delayed()
        }
        "Long-Term Plans" => assert_eq!(top(&p.library, 3), "Storm Crow"),
        "Majestic Genesis" => assert_eq!(
            (field("Storm Crow"), field(BEAR), p.library.len()),
            (1, 2, 18)
        ),
        "Map the Wastes" | "Thunderherd Migration" => {
            assert_eq!(p.library.len(), 19);
            assert!(g.obj(*g.battlefield.last().unwrap()).tapped);
            if n == "Map the Wastes" {
                assert_eq!((counters(BEAR), counters("Shivan Dragon")), (1, 0))
            }
        }
        "Meditate" => {
            draw(4);
            assert_eq!(next(&next(g)).active, B)
        }
        "Mending Hands" => {
            let mut h = g.clone();
            until(&mut h, |s| {
                matches!(s.pending(), Decision::Priority { player: B, .. })
            });
            for expect in [40, 38] {
                let bolt = h.player(B).hand[0];
                submit(&mut h, Action::cast(bolt, vec![Target::Player(B)]));
                settle(&mut h);
                assert_eq!(h.player(B).life, expect);
                if expect == 40 {
                    until(&mut h, |s| {
                        matches!(s.pending(), Decision::Priority { player: B, .. })
                    })
                }
            }
        }
        "Merciless Resolve" => {
            draw(2);
            assert_eq!(yard(BEAR), 1)
        }
        "Metamorphose" => assert_eq!((top(&b.library, 1), field(BEAR), b.hand.len()), (FOE, 1, 0)),
        "Might of the Old Ways" => {
            draw(1);
            assert_eq!(pt(BEAR), (4, 4))
        }
        "Mind Rake" => assert_eq!(
            (
                b.hand.len(),
                b.graveyard.len(),
                p.hand.len(),
                yard("Shivan Dragon")
            ),
            if second { (1, 2, 0, 2) } else { (1, 2, 2, 0) }
        ),
        "Mind Ravel" => {
            assert_eq!(b.hand.len(), 2);
            delayed()
        }
        "Mind Sludge" | "Mire's Malice" => assert_eq!((b.graveyard.len(), b.hand.len()), (2, 1)),
        "Mindstab" => assert_eq!((b.graveyard.len(), b.hand.len()), (3, 0)),
        "Misfortune's Gain" => assert_eq!((foe(FOE), b.life), (1, 44)),
        "Mythos of Brokkos" => assert_eq!(
            (p.hand.len(), p.library.len(), p.graveyard.len()),
            (2, 19, 2)
        ),
        "Olivia's Wrath" => assert_eq!((pt(FOE), pt("Barony Vampire")), ((2, 2), (3, 2))),
        "Part the Waterveil" => assert_eq!(next(g).active, A),
        "Phalanx Tactics" | "Sigil Blessing" => assert_eq!(
            (pt(BEAR), pt(FLY), pt(FOE)),
            (
                if n == "Phalanx Tactics" {
                    (4, 3)
                } else {
                    (5, 5)
                },
                (3, 3),
                (4, 4)
            )
        ),
        "Pile On" => assert_eq!(
            (foe(FOE), yard(BEAR), yard("Storm Crow"), taps()),
            (1, 1, 1, 4)
        ),
        "Pyromatics" => assert_eq!((b.life, obj(FOE).damage), (39, i32::from(second))),
        "Savor the Moment" => {
            let h = next(g);
            assert!(h.active == A && h.obj(find(&h, BEAR)).tapped)
        }
        "Shredded Sails" => assert_eq!(
            (foe("Bone Saw"), foe(FLY)),
            if second { (0, 1) } else { (1, 0) }
        ),
        "Skywhaler's Shot" => assert_eq!(
            (foe(FOE), card(p.library[0]), top(&p.library, 1)),
            (1, "Storm Crow", BEAR)
        ),
        "Smite the Deathless" => assert_eq!(ex("Darksteel Myr"), 1),
        "Snakeform" => {
            draw(1);
            let c = g.characteristics(find(g, FLY));
            assert!(
                c.types.has_subtype("Snake") && c.abilities_removed && !buff(FLY, Keyword::Flying)
            );
            assert_eq!(pt(FLY), (1, 1))
        }
        "Subjugate the Hobbits" => assert_eq!((obj(BEAR).controller, obj(FOE).controller), (A, B)),
        "Summon Undead" => assert_eq!(
            (field(BEAR), yard(BEAR), p.library.len(), p.graveyard.len()),
            (1, 0, 17, 4)
        ),
        "Swell of Courage" => buff_group((4, 4)),
        "Tenacity" | "To Arms!" => {
            assert!(obj(FOE).tapped && !obj(BEAR).tapped && !obj(FLY).tapped);
            if n == "Tenacity" {
                buff_group((3, 3));
                assert!(buff(BEAR, Keyword::Lifelink) && buff(FLY, Keyword::Lifelink))
            } else {
                draw(1)
            }
        }
        "Undercity's Embrace" => assert_eq!((foe(FOE), p.life), (1, 44)),
        "Unmarked Grave" => assert_eq!((p.library.len(), p.graveyard.len()), (19, 2)),
        "Vampiric Fury" => {
            assert!(
                buff("Barony Vampire", Keyword::FirstStrike) && !buff(BEAR, Keyword::FirstStrike)
            );
            assert_eq!((pt("Barony Vampire"), pt(BEAR)), ((5, 2), (2, 2)))
        }
        "Wake the Reflections" => {
            assert_eq!(field(BEAR), 2);
            assert!(g
                .battlefield
                .iter()
                .copied()
                .filter(|&id| card(id) == BEAR)
                .all(|id| g.obj(id).token && stats(g, id) == (2, 2) && g.obj(id).controller == A))
        }
        "Whispers of the Muse" => assert_eq!(
            (p.library.len(), hand(n), hand("Storm Crow")),
            (19, second as usize, 1)
        ),
        "Wrench Mind" => assert_eq!((foe(ROCK), b.hand.len()), (1, 2)),
        "You Find the Villains' Lair" => assert_eq!(
            (
                yard("Storm Crow"),
                yard(BEAR),
                p.library.len(),
                p.hand.len()
            ),
            (1, 1, 18, 0)
        ),
        _ => panic!("unexpected spell {n}"),
    }
}
