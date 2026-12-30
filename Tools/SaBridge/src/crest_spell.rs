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
    match n {
        "Brought Back" | "Simulacrum" => {
            let id = g.player(A).hand[1];
            submit(
                g,
                Action::cast(
                    id,
                    if n == "Simulacrum" {
                        vec![Target::Player(A)]
                    } else {
                        vec![]
                    },
                ),
            );
            settle(g);
        }
        "Invoke the Winds" | "Slave of Bolas" | "Malevolent Whispers" | "Hijack" => {
            let id = find(g, FOE);
            std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
        }
        "All of History, All at Once" | "Experimental Augury" | "Radstorm" => {
            let id = find(g, ROCK);
            let kind = if n == "All of History, All at Once" {
                CounterKind::Named("TIME".into())
            } else {
                CounterKind::P1P1
            };
            std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
                .counters
                .insert(kind, 2);
        }
        _ => (),
    }
}
pub(super) fn check(mut g: Game, r: &Value) {
    prepare(&mut g, r);
    let id = g.player(A).hand[0];
    let ai = practice::bot(&g, A);
    if name(r) == "Clutch of Currents" {
        assert!(
            matches!(&ai,Action::Cast{choices,..} if choices.alt.is_some()&&choices.targets.len()==2)
        );
    }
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
#[path = "crest_spell_extra.rs"]
mod extra;
pub(super) fn activate(g: Game, r: &Value, f: &mut Vec<Value>, a: &[Value]) {
    extra::verify(&g, r);
    if matches!(
        name(r),
        "Constant Mists"
            | "Clutch of Currents"
            | "Doomfall"
            | "Dynacharge"
            | "Elvish Fury"
            | "Gitaxian Probe"
            | "Haze of Rage"
            | "Winding Way"
    ) {
        let mut alt = r.clone();
        alt["second"] = json!(true);
        super::super::wave_tests::client(g, &alt, f, a);
    }
}
pub(super) fn pick(g: &Game, r: &Value, m: &practice::Menu, s: &Selection) -> Option<usize> {
    let n = name(r);
    if n == "Natural Selection" {
        if let Some(j) = m.choices.iter().rposition(|c| {
            matches!(c.answer,Answer::Toggle(id) if !s.cards.contains(&id)) || c.key == "choice:1"
        }) {
            return Some(j);
        }
    }
    let pos = |k: &str| m.choices.iter().position(|c| c.key == k);
    if r["second"] == true
        && (s.hand_menu.is_some()
            || matches!(n, "Doomfall" | "Winding Way")
                && s.cast_path.as_ref().is_some_and(|p| p.modes.is_none()))
    {
        return Some(pos("choice:1").unwrap_or_else(|| {
            panic!(
                "{n} no secondary option {:?}",
                m.choices.iter().map(|c| &c.label).collect::<Vec<_>>()
            )
        }));
    }
    if g.cast_window().is_some() && s.aiming.is_none() {
        return pos("yes");
    }
    if s.hand_menu.is_some() {
        return m.choices.iter().position(|c|matches!(c.answer,Answer::Aim(_,false)|Answer::AimAmount(_))||matches!(&c.answer,Answer::Submit(Action::Cast{choices,..}) if choices.alt.is_none()&&choices.optional_costs.is_empty()&&!choices.kicked));
    }
    if n == "Die Young" && pos("choice:2").is_some() {
        assert_eq!(g.player_counter(A, &CounterKind::Named("ENERGY".into())), 2);
        return pos("choice:2");
    }
    if matches!(
        n,
        "Detonate"
            | "Mind Shatter"
            | "Mind Warp"
            | "Meltdown"
            | "Skeletal Scrying"
            | "Stolen by the Fae"
            | "Die Young"
    ) {
        if let Some(j) = m.choices.iter().position(|c| c.label == "2") {
            return Some(j);
        }
    }
    if n == "Shattering Spree" && s.aiming.is_none() {
        if let Some(j) = pos("choice:0") {
            return Some(j);
        }
    }
    if !s.new_targets.is_empty()
        || !s.cards.is_empty()
        || m.choices
            .iter()
            .any(|c| matches!(c.answer, Answer::Toggle(_) | Answer::PickNewTarget(_)))
    {
        let size = match n {
            "Footbottom Feast" | "Gravepurge" | "Brought Back" | "Collected Company"
            | "Ancient Excavation" | "Scapeshift" | "Mind Warp" | "Skeletal Scrying" => 2,
            "Far Wanderings" => 3,
            "Wildfire" => 4,
            "Magmatic Sinkhole" => 5,
            "Temporal Trespass" => 8,
            _ => 1,
        };
        if s.cards.len() + s.new_targets.len() < size {
            if let Some(j) = m.choices.iter().position(|c| match c.answer {
                Answer::Toggle(id) => !s.cards.contains(&id),
                Answer::PickNewTarget(t) => !s.new_targets.contains(&t),
                _ => false,
            }) {
                return Some(j);
            }
        } else if let Some(j) = pos("ok") {
            return Some(j);
        }
    }
    if matches!(
        n,
        "Eat to Extinction"
            | "Fading Hope"
            | "Fated Conflagration"
            | "Play with Fire"
            | "Foresee"
            | "Graven Lore"
    ) {
        if let Some(j) = m
            .choices
            .iter()
            .position(|c| matches!(c.answer, Answer::Arrange(_, 1)))
        {
            return Some(j);
        }
    }
    if n == "Wash Out" {
        return m.choices.iter().position(|c| c.label.contains("绿"));
    }
    if matches!(
        n,
        "Bandage"
            | "Blightning"
            | "Flare"
            | "Gerrard's Verdict"
            | "Gitaxian Probe"
            | "Mind Shatter"
            | "Mind Warp"
            | "Natural Selection"
            | "Peek"
            | "Play with Fire"
            | "Reminisce"
            | "Skewer the Critics"
    ) {
        if let Some(j) = pos("player:2") {
            return Some(j);
        }
    }
    let target = match n {
        "Bile Blight" | "Ancestral Anger" | "Arrester's Zeal" | "Dynacharge" | "Elvish Fury"
        | "Fevered Strength" | "Geistwave" | "Might of Old Krosa" | "Simulacrum"
        | "Strength of Arms" | "Fading Hope" | "Stolen by the Fae" => BEAR,
        "Detonate" => "Mind Stone",
        "Star of Extinction" => "Island",
        "Gleeful Sabotage" | "Shattering Spree" | "Shenanigans" => "Bone Saw",
        _ => FOE,
    };
    if let Some(j) = g
        .battlefield
        .iter()
        .rev()
        .filter(|&&id| g.obj(id).card.name == target)
        .find_map(|id| pos(&format!("card:{}", id.0 + 1)))
    {
        return Some(j);
    }
    None
}
pub(super) fn resolved(g: &Game, r: &Value) {
    extra::after(g, r);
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
    if r["second"] == true {
        let buyback = matches!(n, "Constant Mists" | "Elvish Fury" | "Haze of Rage");
        assert_eq!((hand(n), yard(n)), (buyback as usize, (!buyback) as usize));
        match n {
            "Clutch of Currents" => {
                assert_eq!(back(FOE), 1);
                let lands = g
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&id| g.is_creature(id))
                    .collect::<Vec<_>>();
                assert_eq!(lands.len(), 1);
                assert_eq!(stats(g, lands[0]), (3, 3));
                assert!(kw(g, lands[0], Keyword::Haste));
                assert_eq!(g.obj(lands[0]).counters.get(&CounterKind::P1P1), Some(&3));
            }
            "Constant Mists" => assert_eq!((p.graveyard.len(), g.battlefield.len()), (1, 11)),
            "Doomfall" => assert_eq!((field(FOE), ex(FOE), b.hand.len()), (1, 1, 1)),
            "Dynacharge" => assert_eq!((pt(BEAR), pt(FLY), pt(FOE)), ((4, 2), (4, 2), (4, 4))),
            "Elvish Fury" => assert_eq!(pt(BEAR), (4, 4)),
            "Gitaxian Probe" => {
                draw(1);
                assert_eq!(p.life, 38)
            }
            "Haze of Rage" => assert_eq!(pt(BEAR), (3, 2)),
            "Winding Way" => assert_eq!(
                (
                    yard(BEAR),
                    yard("Storm Crow"),
                    hand("Island"),
                    hand("Swamp"),
                    p.library.len()
                ),
                (1, 1, 1, 1, 16)
            ),
            _ => unreachable!(),
        }
        return;
    }
    if matches!(
        n,
        "Into the Time Vortex"
            | "Surreal Memoir"
            | "Temporal Mastery"
            | "Temporal Trespass"
            | "Time Stop"
    ) {
        assert_eq!(count(g, &p.exile, n), 1, "exile {n}");
    } else {
        assert_eq!(
            yard(n),
            if n == "Ancestral Anger" { 3 } else { 1 },
            "graveyard {n}"
        )
    }
    match n {
        "Aftershock" => assert_eq!((p.life, foe(FOE)), (37, 1)),
        "All of History, All at Once" => assert_eq!(
            obj(ROCK).counters.get(&CounterKind::Named("TIME".into())),
            Some(&3)
        ),
        "Ancestral Anger" => {
            draw(1);
            assert_eq!(pt(BEAR), (5, 2));
            assert!(buff(BEAR, Keyword::Trample));
        }
        "Ancient Excavation" => assert_eq!(
            (p.hand.len(), p.library.len(), p.graveyard.len()),
            (2, 18, 3)
        ),
        "Appetite for Brains" | "Castigate" => {
            assert_eq!((ex(FOE), back("Forest"), b.hand.len()), (1, 1, 1))
        }
        "Arrester's Zeal" => {
            assert_eq!(pt(BEAR), (4, 4));
            assert!(buff(BEAR, Keyword::Flying));
        }
        "Assassin's Strike" => assert_eq!((foe(FOE), b.hand.len(), b.graveyard.len()), (1, 2, 2)),
        "Bandage" => {
            assert_eq!(p.hand.len(), 1);
            let mut h = g.clone();
            let id = h.player(A).hand[0];
            assert_eq!(card(id), "Shock");
            submit(&mut h, Action::cast(id, vec![Target::Player(B)]));
            settle(&mut h);
            assert_eq!(h.player(B).life, 39);
        }
        "Banishing Stroke" => assert_eq!(
            (field(FOE), b.library.len(), card(b.library[0])),
            (0, 16, FOE)
        ),
        "Bile Blight" => {
            assert_eq!((foe(BEAR), pt(FOE)), (2, (4, 4)))
        }
        "Blessed Reversal" => assert_eq!(p.life, 40),
        "Blightning" => assert_eq!((b.life, b.hand.len(), b.graveyard.len()), (37, 1, 2)),
        "Blinding Light" => {
            assert!(obj(FLY).tapped && obj(FOE).tapped && !obj("Serra Angel").tapped)
        }
        "Bond of Discipline" => {
            assert!(obj(FOE).tapped && !buff(FOE, Keyword::Lifelink));
            for x in [BEAR, FLY, "Serra Angel"] {
                assert!(!obj(x).tapped && buff(x, Keyword::Lifelink))
            }
        }
        "Brought Back" => {
            assert!(obj(BEAR).tapped && obj(FLY).tapped);
            assert_eq!((yard("Storm Crow"), foe(FOE)), (1, 1))
        }
        "Chilling Trap" => {
            assert_eq!(pt(FOE), (0, 4));
            draw(1)
        }
        "Clutch of Currents" | "Just the Wind" | "Unsubstantiate" => {
            assert_eq!((back(FOE), field(FOE)), (1, 0))
        }
        "Collected Company" => assert_eq!(
            (field(BEAR), field(FLY), field(FOE), p.library.len()),
            (1, 1, 1, 18)
        ),
        "Come Back Wrong"
        | "Slave of Bolas"
        | "Hijack"
        | "Malevolent Whispers"
        | "Invoke the Winds" => {
            assert_eq!(obj(FOE).controller, A);
            assert!(!obj(FOE).tapped);
            assert_eq!(
                buff(FOE, Keyword::Haste),
                !matches!(n, "Come Back Wrong" | "Invoke the Winds")
            );
            assert_eq!(
                pt(FOE),
                if n == "Malevolent Whispers" {
                    (6, 4)
                } else {
                    (4, 4)
                }
            );
            let h = next(g);
            if matches!(n, "Come Back Wrong" | "Slave of Bolas") {
                assert_eq!(count(&h, &h.player(B).graveyard, FOE), 1)
            } else {
                let id = find(&h, FOE);
                assert_eq!(
                    h.obj(id).controller,
                    if n == "Invoke the Winds" { A } else { B }
                );
                assert_eq!(stats(&h, id), (4, 4));
                assert!(!kw(&h, id, Keyword::Haste))
            }
        }
        "Constant Mists" => assert_eq!(b.life, 40),
        "Crashing Tide" => {
            assert_eq!(back(FOE), 1);
            draw(1)
        }
        "Cruel Revival" => assert_eq!((foe(FOE), hand("Walking Corpse"), yard(BEAR)), (1, 1, 1)),
        "Deluge" => assert!(obj(FOE).tapped && !obj(FLY).tapped && !obj("Serra Angel").tapped),
        "Detonate" => assert_eq!((foe("Mind Stone"), b.life), (1, 38)),
        "Die Young" => {
            assert_eq!(pt(FOE), (2, 2));
            assert_eq!(g.player_counter(A, &CounterKind::Named("ENERGY".into())), 0);
        }
        "Divine Gambit" => assert_eq!((ex(FOE), field(BEAR), b.hand.len()), (1, 1, 0)),
        "Doomfall" => assert_eq!((ex(FOE), field(FOE), b.hand.len()), (1, 0, 2)),
        "Dragonstorm" => assert_eq!((field("Shivan Dragon"), p.library.len()), (1, 22)),
        "Dynacharge" => assert_eq!((pt(BEAR), pt(FLY)), ((4, 2), (2, 2))),
        "Eat to Extinction" => {
            assert_eq!((ex(FOE), yard("Storm Crow"), p.library.len()), (1, 1, 19))
        }
        "Elvish Fury" => assert_eq!(pt(BEAR), (4, 4)),
        "Enervate" => {
            assert!(obj(FOE).tapped);
            delayed()
        }
        "Experimental Augury" => {
            draw(1);
            assert_eq!(pt(ROCK), (4, 4))
        }
        "Fading Hope" => assert_eq!(
            (
                back(BEAR),
                card(p.library[0]),
                card(*p.library.last().unwrap())
            ),
            (1, "Storm Crow", "Island")
        ),
        "Far Wanderings" => {
            assert_eq!((p.library.len(), g.battlefield.len()), (17, 14));
            assert!(g
                .battlefield
                .iter()
                .rev()
                .take(3)
                .all(|&id| g.obj(id).tapped))
        }
        "Fated Conflagration" => assert_eq!(
            (foe(FOE), card(p.library[0]), card(p.library[1])),
            (1, "Island", "Storm Crow")
        ),
        "Fevered Strength" => {
            assert_eq!(pt(BEAR), (4, 2));
            delayed()
        }
        "Flare" => {
            assert_eq!(b.life, 39);
            delayed()
        }
        "Footbottom Feast" | "Gravepurge" => {
            assert_eq!(
                (
                    hand(BEAR) + hand(FLY),
                    yard(BEAR),
                    yard(FLY),
                    p.library.len()
                ),
                (1, 0, 0, 21)
            );
            assert!(matches!(card(*p.library.last().unwrap()), BEAR | FLY))
        }
        "Foresee" => {
            draw(2);
            assert_eq!(hand("Forest"), 2)
        }
        "Geistwave" => assert_eq!((hand(BEAR), p.hand.len(), p.library.len()), (1, 2, 19)),
        "Gerrard's Verdict" => assert_eq!((p.life, b.graveyard.len(), b.hand.len()), (46, 2, 1)),
        "Gitaxian Probe" | "Peek" => {
            draw(1);
            assert_eq!(b.hand.len(), 3)
        }
        "Gleeful Sabotage" | "Shattering Spree" | "Shenanigans" => {
            assert_eq!((foe("Bone Saw"), field("Ornithopter")), (1, 1))
        }
        "Graven Lore" => {
            draw(3);
            assert_eq!(hand("Forest"), 3)
        }
        "Haze of Rage" => assert_eq!((pt(BEAR), pt(FOE)), ((3, 2), (4, 4))),
        "Ichor Slick" => assert_eq!(pt(FOE), (1, 1)),
        "Infernal Contract" => {
            draw(4);
            assert_eq!(p.life, 19)
        }
        "Into the Time Vortex" => assert_eq!(field(BEAR) + field(FLY) + field(FOE), 2),
        "Lay Down Arms" => assert_eq!((ex(FOE), b.life), (1, 43)),
        "Lethal Sting" => assert_eq!((foe(FOE), pt(BEAR)), (1, (1, 1))),
        "Magmatic Sinkhole" => assert_eq!((foe(FOE), p.exile.len()), (1, 5)),
        "Meltdown" => assert_eq!(
            (foe(ROCK), foe("Mind Stone"), field("Darksteel Ingot")),
            (1, 1, 1)
        ),
        "Might of Old Krosa" => assert_eq!(pt(BEAR), (6, 6)),
        "Mind Shatter" | "Mind Warp" => assert_eq!((b.graveyard.len(), b.hand.len()), (2, 1)),
        "Mugging" => {
            assert_eq!(obj(FOE).damage, 2);
            assert!(buff(FOE, Keyword::CantBlock))
        }
        "Natural Selection" => assert_eq!(
            b.library
                .iter()
                .rev()
                .take(3)
                .map(|&i| card(i))
                .collect::<Vec<_>>(),
            ["Swamp", "Island", "Plains"]
        ),
        "Oblation" => assert_eq!(
            (
                field(FOE),
                b.library.len(),
                b.hand.len(),
                count(g, &b.hand, FOE) + count(g, &b.library, FOE)
            ),
            (0, 14, 5, 1)
        ),
        "Oust" => assert_eq!((card(b.library[b.library.len() - 2]), b.life), (FOE, 43)),
        "Path of Peace" => assert_eq!((foe(FOE), b.life), (1, 44)),
        "Personal Tutor" => assert_eq!(card(*p.library.last().unwrap()), "Divination"),
        "Pest Control" => assert_eq!(
            (
                yard(ROCK),
                foe("Sol Ring"),
                field("Mind Stone"),
                field(BEAR)
            ),
            (1, 1, 1, 1)
        ),
        "Play with Fire" => assert_eq!(
            (b.life, card(p.library[0]), card(*p.library.last().unwrap())),
            (38, "Storm Crow", "Island")
        ),
        "Radstorm" => assert_eq!(pt(ROCK), (4, 4)),
        "Reforge the Soul" => assert_eq!(
            (
                yard("Shivan Dragon"),
                p.hand.len(),
                b.hand.len(),
                b.graveyard.len()
            ),
            (2, 7, 7, 3)
        ),
        "Reminisce" => assert_eq!(
            (
                b.graveyard.len(),
                b.library.len(),
                count(g, &b.library, BEAR)
            ),
            (0, 18, 1)
        ),
        "Scapeshift" => {
            assert_eq!(
                (p.graveyard.len(), p.library.len(), g.battlefield.len()),
                (3, 18, 11)
            );
            assert!(g
                .battlefield
                .iter()
                .rev()
                .take(2)
                .all(|&id| g.obj(id).tapped))
        }
        "Shivan Meteor" | "Terminal Agony" | "Void Rend" => assert_eq!(foe(FOE), 1),
        "Simulacrum" => assert_eq!((p.life, yard(BEAR)), (40, 1)),
        "Skeletal Scrying" => {
            draw(2);
            assert_eq!((p.life, p.exile.len(), p.graveyard.len()), (38, 2, 2))
        }
        "Skewer the Critics" => assert_eq!(b.life, 37),
        "Spitting Image" => {
            assert_eq!(field(FOE), 2);
            assert!(g.battlefield.iter().any(|&id| g.obj(id).token
                && g.obj(id).controller == A
                && card(id) == FOE
                && stats(g, id) == (4, 4)))
        }
        "Star of Extinction" => assert_eq!((foe("Island"), foe(FOE), yard(BEAR)), (1, 1, 1)),
        "Stolen by the Fae" | "Strength of Arms" => {
            let fae = n == "Stolen by the Fae";
            let tokens: Vec<_> = g
                .battlefield
                .iter()
                .copied()
                .filter(|&id| g.obj(id).token)
                .collect();
            if fae {
                assert_eq!(back(BEAR), 1)
            } else {
                assert_eq!(pt(BEAR), (4, 4))
            }
            assert_eq!(tokens.len(), if fae { 2 } else { 1 });
            for id in tokens {
                assert_eq!(
                    (
                        g.obj(id).controller,
                        stats(g, id),
                        kw(g, id, Keyword::Flying)
                    ),
                    (A, (1, 1), fae)
                )
            }
        }
        "Surreal Memoir" => assert_eq!(
            (
                hand("Lightning Bolt") + hand("Shock"),
                yard(BEAR),
                p.graveyard.len()
            ),
            (1, 1, 2)
        ),
        "Syphon Soul" => assert_eq!((p.life, b.life), (42, 38)),
        "Telling Time" => {
            draw(1);
            assert_eq!(
                (
                    card(p.hand[0]),
                    card(*p.library.last().unwrap()),
                    card(p.library[0])
                ),
                ("Storm Crow", BEAR, "Island")
            )
        }
        "Temporal Mastery" | "Temporal Trespass" => {
            assert_eq!(next(g).active, A);
            if n == "Temporal Trespass" {
                assert_eq!(p.exile.len(), 9)
            }
        }
        "Time Stop" => {
            let mut h = g.clone();
            until(&mut h, |s| s.step == Step::Main1 && settled(s));
            assert_eq!(h.active, B);
            assert_eq!(h.turn, 6)
        }
        "Tinker" => assert_eq!(
            (yard("Bone Saw"), field("Mind Stone"), p.library.len()),
            (1, 1, 20)
        ),
        "Unlicensed Disintegration" => assert_eq!((foe(FOE), b.life), (1, 37)),
        "Wash Out" => assert_eq!(
            (hand(BEAR), back(FOE), field(FLY), field("Storm Crow")),
            (1, 1, 1, 1)
        ),
        "Wildfire" => assert_eq!(
            (
                p.graveyard.len(),
                b.graveyard.len(),
                yard(BEAR),
                foe(FOE),
                foe("Serra Angel"),
                obj("Colossal Dreadmaw").damage
            ),
            (6, 6, 1, 1, 1, 4)
        ),
        "Winding Way" => assert_eq!(
            (
                hand(BEAR),
                hand("Storm Crow"),
                yard("Island"),
                yard("Swamp"),
                p.library.len()
            ),
            (1, 1, 1, 1, 16)
        ),
        _ => panic!("unexpected spell {n}"),
    }
}
