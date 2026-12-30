use super::*;
use mtg_engine::card::{CounterKind, Keyword};
use mtg_engine::Step;
const BEAR: &str = "Runeclaw Bear";
fn idx(r: &Value) -> usize {
    r["seq"].as_u64().unwrap() as usize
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
fn count(g: &Game, zone: &[ObjectId], n: &str) -> usize {
    zone.iter().filter(|&&id| g.obj(id).card.name == n).count()
}
fn stats(g: &Game, c: ObjectId) -> (i32, i32) {
    let v = g.card_view(c);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn kw(g: &Game, c: ObjectId, k: Keyword) -> bool {
    g.card_view(c).keywords.contains(&k)
}
fn submit(g: &mut Game, a: Action) {
    g.submit(g.pending().player().unwrap(), a.clone())
        .unwrap_or_else(|e| panic!("{a:?} {e:?}"));
}
pub(super) fn check(mut g: Game, r: &Value) {
    prepare(&mut g, r);
    // Isolate the source when a large follow-up would consume the available mana.
    if matches!(
        idx(r),
        7865 | 7880 | 7899 | 7915 | 7939 | 7958 | 8011 | 8052 | 8062 | 8102 | 8103
    ) {
        let mut d = practice::catalog_db(&[]);
        let mut fx = r["fixture"].clone();
        fx["players"][0]["hand"] = json!([name(r)]);
        g = mtg_engine::scenario::build(&mut d, &serde_json::from_value(fx).unwrap()).unwrap();
        prepare(&mut g, r);
    }
    let src = g.player(A).hand[0];
    let mut ai = practice::bot(&g, A);
    for _ in 0..4 {
        if matches!(ai, Action::Cast{card,..}|Action::PlayLand{card,..} if card==src) {
            break;
        }
        assert!(
            matches!(ai, Action::Cast { .. } | Action::PlayLand { .. }),
            "AI {} {ai:?}",
            name(r)
        );
        submit(&mut g, ai);
        advance(&mut g, quiet);
        ai = practice::bot(&g, A);
    }
    assert!(
        matches!(ai,Action::Cast{card,..}|Action::PlayLand{card,..} if card==src),
        "AI {} {ai:?}",
        name(r)
    );
    submit(&mut g, ai);
    let mut simultaneous = 0;
    for _ in 0..120 {
        if idx(r) == 8030 {
            let count = g
                .stack
                .iter()
                .filter(|s| g.obj(s.source).card.name == name(r))
                .count();
            simultaneous = simultaneous.max(count);
        }
        if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
            if idx(r) == 8030 {
                assert_eq!(
                    simultaneous, 2,
                    "partner search and support must both trigger"
                );
            }
            return;
        }
        let who = g.pending().player().unwrap();
        let a = if matches!(g.pending(), Decision::Priority { .. }) {
            Action::Pass
        } else {
            practice::bot(&g, who)
        };
        submit(&mut g, a)
    }
    panic!("AI did not finish")
}
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..180 {
        if done(g) {
            return;
        }
        let a = match g.pending() {
            Decision::PickTargets { options, max, .. } => Action::PickTargets {
                targets: if g
                    .objects
                    .iter()
                    .any(|o| o.card.name == "Where Ancients Tread")
                    && options.contains(&Target::Player(B))
                {
                    vec![Target::Player(B)]
                } else {
                    options.into_iter().take(max).collect()
                },
            },
            Decision::PickCards { options, max, .. } => Action::PickCards {
                cards: options.into_iter().take(max).collect(),
            },
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::PayCost,
                ..
            } => Action::yes(true),
            Decision::PickOptions { min: 1, max: 1, .. } => Action::PickOptions { picks: vec![0] },
            _ => mtg_engine::scenario::default_answer(g).unwrap().1,
        };
        submit(g, a)
    }
    panic!("{:?}", g.pending())
}
fn quiet(g: &Game) -> bool {
    g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. })
}
fn declare(g: &mut Game, id: ObjectId) {
    advance(g, |s| {
        s.active == A
            && matches!(s.pending(), Decision::DeclareAttackers { .. })
            && s.attack_candidates().contains(&id)
    });
    submit(
        g,
        Action::DeclareAttackers {
            attackers: vec![(id, Target::Player(B))],
        },
    );
}
fn attack(g: &mut Game, id: ObjectId) {
    declare(g, id);
    advance(g, quiet)
}

pub(super) fn activate(g: Game, r: &Value, _: &mut Vec<Value>, _: &[Value]) {
    let i = idx(r);
    if matches!(i, 7855 | 7954 | 7962 | 7979 | 8000) {
        alternate_event(r);
        return;
    }
    if i == 7918 {
        // Both unanimous votes and a split must resolve each vote separately.
        for numbers in 0..=2 {
            let mut vote = g.clone();
            let card = vote.player(A).hand[0];
            submit(&mut vote, Action::cast(card, vec![]));
            for (j, who) in [A, B].into_iter().enumerate() {
                advance(&mut vote, |s| {
                    matches!(s.pending(), Decision::PickOptions { .. })
                });
                assert_eq!(vote.pending().player(), Some(who));
                submit(
                    &mut vote,
                    Action::PickOptions {
                        picks: vec![usize::from(j < numbers)],
                    },
                );
            }
            advance(&mut vote, quiet);
            assert_eq!(plus(&vote, find(&vote, name(r))) as usize, 2 - numbers);
            assert_eq!(tokens(&vote, "Soldier").len(), numbers);
        }
        return;
    }
    if i == 7977 {
        specialize(r);
        return;
    }
    if !matches!(
        i,
        7827 | 7842 | 7861 | 7980 | 7989 | 7994 | 8061 | 8097 | 8107
    ) {
        return;
    }
    // Visit the other printed modes even when the basic client path has only
    // one legal choice. The menu must map each mode back to its engine index.
    for branch in 1..=if matches!(i, 7827 | 7842) { 2 } else { 1 } {
        let mut h = g.clone();
        let src = h.player(A).hand[0];
        submit(&mut h, Action::cast(src, vec![]));
        if matches!(i, 7861 | 7989) {
            advance(&mut h, quiet);
            let card = h.player(A).hand[0];
            submit(&mut h, Action::PlayLand { card, back: false });
        }
        advance(&mut h, |s| {
            matches!(
                s.pending(),
                Decision::PickOptions {
                    purpose: mtg_engine::decision::Purpose::TriggerMode,
                    ..
                }
            )
        });
        let m = practice::menu(&h, &Selection::default(), false).unwrap();
        assert!(m.choices[branch]
            .label
            .chars()
            .any(|c| ('一'..='龥').contains(&c)));
        let Answer::Submit(choice) = m.choices[branch].answer.clone() else {
            panic!("mode selection")
        };
        submit(&mut h, choice);
        if let Decision::PickTargets { options, .. } = h.pending() {
            let t = match i {
                7842 | 7861 => Target::Player(B),
                8097 => Target::Object(h.player(A).graveyard[0]),
                7980 => Target::Object(find(&h, ROCK)),
                _ => Target::Object(find(&h, BEAR)),
            };
            assert!(options.contains(&t));
            submit(&mut h, Action::PickTargets { targets: vec![t] });
        }
        if matches!(i, 7994 | 8107) {
            advance(&mut h, |s| matches!(s.pending(), Decision::Arrange { .. }));
            let mut sel = Selection::default();
            for _ in 0..3 {
                let menu = practice::menu(&h, &sel, false).unwrap();
                let pick = menu
                    .choices
                    .iter()
                    .find(|c| c.key.starts_with("scry-bottom:"))
                    .or_else(|| menu.choices.iter().find(|c| c.key == "confirm-scry"))
                    .unwrap();
                match pick.answer.clone() {
                    Answer::Arrange(id, pile) => {
                        sel.piles[pile].push(id);
                    }
                    Answer::Submit(a) => {
                        submit(&mut h, a);
                        break;
                    }
                    _ => panic!("unexpected surveil"),
                }
            }
        }
        advance(&mut h, quiet);
        let a = h.player(A);
        let b = h.player(B);
        match i {
            7827 if branch == 1 => assert_eq!(count(&h, &b.hand, BEAR), 1),
            7827 => assert_eq!(a.hand.len(), 1),
            7842 if branch == 1 => assert_eq!((a.hand.len(), a.life), (1, 39)),
            7842 => assert_eq!(count(&h, &b.exile, BEAR), 1),
            7861 => assert_eq!((a.life, b.life), (42, 38)),
            7980 => assert_eq!(count(&h, &b.graveyard, ROCK), 1),
            7989 => assert!(!h.can_block(find(&h, BEAR), find(&h, ELF))),
            7994 | 8107 => assert_eq!(a.library.len(), 18),
            8061 => assert_eq!(count(&h, &a.graveyard, BEAR), 1),
            8097 => assert_eq!(count(&h, &a.hand, "Bone Saw"), 1),
            _ => unreachable!(),
        }
    }
}
// Keep separate event setups independent of the recorded client choices.
fn alternate_event(r: &Value) {
    let mut db = practice::catalog_db(&[]);
    let mut fixture = r["fixture"].clone();
    let p = &mut fixture["players"][0];
    let source = name(r);
    let desert = "Cradle of the Accursed";
    let shuttle = "Test Shuttle";
    match idx(r) {
        7855 => {
            p["hand"] = json!([source, CH, CH]);
            p["battlefield"] = json!(vec!["Swamp"; 6]);
        }
        7954 => p["library"] = json!([BEAR, desert, ROCK]),
        7962 => {
            p["library"] = json!([source, FOE, ROCK]);
            // "Another" excludes only the entering object. A second Matcher
            // already on the battlefield makes the same library copy legal.
            let mut with_copy = fixture.clone();
            with_copy["players"][0]["battlefield"]
                .as_array_mut()
                .unwrap()
                .push(json!(source));
            let mut second =
                mtg_engine::scenario::build(&mut db, &serde_json::from_value(with_copy).unwrap())
                    .unwrap();
            play(&mut second, source);
            assert_eq!(count(&second, &second.player(A).hand, source), 1);
            assert_eq!(second.player(A).library.len(), 2);
        }
        7979 => p["library"] = json!(["Plains", "Forest", "Island", "Mountain"]),
        8000 => {
            // No Spacecraft printing in this batch. Only the support spell is synthetic.
            db.add_custom_card("Name:Test Shuttle\nManaCost:1\nTypes:Artifact Spacecraft");
            p["hand"] = json!([source, shuttle]);
        }
        _ => unreachable!(),
    }
    let mut g =
        mtg_engine::scenario::build(&mut db, &serde_json::from_value(fixture).unwrap()).unwrap();
    play(&mut g, source);
    let id = find(&g, source);
    match idx(r) {
        7855 => {
            for _ in 0..2 {
                play(&mut g, CH);
                assert_eq!((plus(&g, id), g.player(B).life), (1, 38));
            }
        }
        7954 => {
            assert_eq!(count(&g, &g.player(A).hand, desert), 1);
            assert_eq!(stats(&g, id), (1, 2));
            drop_land(&mut g);
            assert_eq!(stats(&g, id), (2, 3));
        }
        7962 => {
            assert!(
                g.player(A).hand.is_empty(),
                "wrong search result: {:?}",
                g.player(A)
                    .hand
                    .iter()
                    .map(|&x| &g.obj(x).card.name)
                    .collect::<Vec<_>>()
            );
            assert_eq!(g.player(A).library.len(), 3);
        }
        7979 => {
            assert!(g.player(A).hand.is_empty());
            assert_eq!(g.player(A).graveyard.len(), 3);
            assert_eq!(plus(&g, id), 1);
        }
        8000 => {
            play(&mut g, ROCK);
            assert_eq!(plus(&g, id), 0);
            let card = g.player(A).hand[0];
            assert_eq!(g.obj(card).card.name, shuttle);
            submit(&mut g, Action::cast(card, vec![]));
            advance(&mut g, |s| {
                matches!(s.pending(), Decision::PickTargets { .. })
            });
            submit(
                &mut g,
                Action::PickTargets {
                    targets: vec![Target::Object(id)],
                },
            );
            advance(&mut g, |s| s.stack.len() == 1 && plus(s, id) == 1);
            assert_eq!(g.obj(g.stack[0].source).card.name, shuttle);
            advance(&mut g, quiet);
            assert_eq!(plus(&g, id), 1);
        }
        _ => unreachable!(),
    }
}
const ELF: &str = "Llanowar Elves";
const FLY: &str = "Storm Crow";
const ROCK: &str = "Memnite";
const FOE: &str = "Rumbling Baloth";
const CH: &str = "Changeling Outcast";
const ZOM: &str = "Walking Corpse";
fn cast(g: &mut Game, w: PlayerId, n: &str, t: Vec<Target>) {
    advance(g, |s| quiet(s) && s.pending().player() == Some(w));
    let c = *g
        .player(w)
        .hand
        .iter()
        .find(|&&x| g.obj(x).card.name == n)
        .expect(n);
    submit(g, Action::cast(c, t));
    advance(g, quiet)
}
fn play(g: &mut Game, n: &str) {
    cast(g, A, n, vec![])
}
fn target(g: &mut Game, w: PlayerId, n: &str, x: ObjectId) {
    cast(g, w, n, vec![Target::Object(x)])
}
fn drop_land(g: &mut Game) {
    let card = g.player(A).hand[0];
    submit(g, Action::PlayLand { card, back: false });
    advance(g, quiet)
}
fn next(g: &mut Game) {
    advance(g, |s| s.active == B && s.step == Step::Main1 && quiet(s))
}
fn shots(g: &mut Game, w: PlayerId) {
    advance(g, |s| quiet(s) && s.pending().player() == Some(w));
    let a=g.legal_actions_of_card(w,find(g,"Prodigal Sorcerer")).into_iter()
 .find(|a|matches!(a,Action::Activate{choices,..}if choices.targets.iter().flatten().any(|&t|t==Target::Player(if w==A{B}else{A})))).unwrap();
    submit(g, a)
}
pub(super) fn prepare(g: &mut Game, r: &Value) {
    let i = idx(r);
    match i {
        7847 | 7922 => play(g, ROCK),
        7857 | 7878 | 7986 | 8063 => target(g, A, "Shock", find(g, ROCK)),
        7874 | 7927 | 8083 => {
            attack(g, find(g, BEAR));
            advance(g, |s| s.step == Step::Main2 && quiet(s))
        }
        7877 | 8053 | 7983 | 7939 => {
            let x = find(g, if i == 8053 { ROCK } else { BEAR });
            std::sync::Arc::make_mut(&mut g.objects[x.0 as usize])
                .counters
                .insert(
                    if i == 7939 {
                        CounterKind::M1M1
                    } else {
                        CounterKind::P1P1
                    },
                    1,
                );
        }
        7895 | 7907 | 7929 => {
            play(g, "Corsair Captain");
            let x = *g.battlefield.iter().find(|&&x| g.obj(x).token).unwrap();
            let a = Action::ActivateMana {
                source: x,
                index: 0,
                color: Some(mtg_engine::mana::Color::B),
            };
            submit(g, a);
            advance(g, quiet)
        }
        7914 | 8028 => {
            let x = find(g, ROCK);
            std::sync::Arc::make_mut(&mut g.objects[x.0 as usize]).token = true;
        }
        7951 => play(g, "Revitalize"),
        7982 => {
            shots(g, B);
            advance(g, quiet)
        }
        8085 => {
            shots(g, A);
            let mut unopposed = g.clone();
            advance(&mut unopposed, quiet);
            assert_eq!(unopposed.player(B).life, 39);
        }
        8086 => submit(g, Action::cast(g.player(A).hand[1], vec![])),
        _ => (),
    }
    if matches!(i, 7857 | 7886 | 7893 | 8005 | 8034 | 8043 | 8044 | 8069) {
        let x = find(
            g,
            if i == 7886 {
                "Mountain Goat"
            } else if i == 7857 {
                BEAR
            } else {
                BEAR
            },
        );
        std::sync::Arc::make_mut(&mut g.objects[x.0 as usize]).tapped = true;
    }
    g.refresh();
}
pub(super) fn pick(g: &Game, r: &Value, m: &practice::Menu, s: &Selection) -> Option<usize> {
    let i = idx(r);
    if matches!(i, 7850 | 7860) && s.piles.iter().all(|p| p.is_empty()) {
        if let Some(k) = m
            .choices
            .iter()
            .position(|c| c.key.starts_with("scry-bottom:"))
        {
            return Some(k);
        }
    }
    if matches!(i, 7996 | 8066) {
        if let Some(k)=m.choices.iter().position(|c|matches!(c.answer,Answer::Toggle(x) if g.obj(x).card.name=="Plains"&&!s.cards.contains(&x))){return Some(k)}
    }
    if matches!(
        i,
        7834 | 7863 | 7870 | 7873 | 7879 | 7908 | 7912 | 8032 | 8035 | 8099 | 8108
    ) {
        let x = if matches!(i, 7870 | 8035 | 8108) {
            5
        } else {
            2
        };
        if let Some(k)=m.choices.iter().position(|c|matches!(&c.answer,Answer::Submit(Action::Cast{choices,..})|Answer::AimAmount(Action::Cast{choices,..}) if choices.x==x)){return Some(k)}
    }
    if matches!(i, 7901 | 7946 | 7960 | 8001 | 8068 | 8104 | 8108) {
        if let Some(j) = m.choices.iter().position(|c| c.key == "player:2") {
            return Some(j);
        }
    }
    if s.hand_menu.is_some() {
        return m.choices.iter().position(|c|matches!(&c.answer, Answer::Submit(Action::Cast{choices,..}) if !choices.face_down && choices.alt.is_none() && choices.kicked==(i==8049)));
    }
    let wants: &[&str] = match i {
        7844 | 7846 | 7963 | 8036 | 8046 | 8061 | 8088 | 8053 | 7985 => &[BEAR],
        8007 | 8031 => &[ELF],
        7964 => &[ZOM],
        8081 => &[CH, "Merfolk of the Pearl Trident"],
        8030 | 8094 | 8097 => &[BEAR, ROCK],
        8028 => &[BEAR],
        8107 => &[BEAR],
        _ => &[],
    };
    for &n in wants {
        if let Some(&x) = g.battlefield.iter().find(|&&x| g.obj(x).card.name == n) {
            if !s.new_targets.contains(&Target::Object(x)) && !s.cards.contains(&x) {
                if let Some(j) = m
                    .choices
                    .iter()
                    .position(|c| c.key == format!("card:{}", x.0 + 1))
                {
                    return Some(j);
                }
            }
        }
    }
    if matches!(i, 7868 | 8035)
        && !s.cards.is_empty()
        && s.cards.len() < if i == 7868 { 2 } else { 5 }
    {
        if let Some(j) = m
            .choices
            .iter()
            .position(|c| matches!(c.answer,Answer::Toggle(x) if !s.cards.contains(&x)))
        {
            return Some(j);
        }
    }
    None
}
fn tokens(g: &Game, t: &str) -> Vec<ObjectId> {
    g.battlefield
        .iter()
        .copied()
        .filter(|&x| {
            (g.obj(x).token || g.obj(x).token_card) && g.characteristics(x).types.has_subtype(t)
        })
        .collect()
}
fn body(g: &Game, t: &str, n: usize, p: i32, v: i32) -> ObjectId {
    let xs = tokens(g, t);
    assert_eq!(xs.len(), n, "{t}");
    for &x in &xs {
        assert_eq!(stats(g, x), (p, v), "{t}")
    }
    xs[0]
}
fn plus(g: &Game, x: ObjectId) -> u32 {
    g.obj(x)
        .counters
        .get(&CounterKind::P1P1)
        .copied()
        .unwrap_or(0) as u32
}
pub(super) fn resolved(g: &Game, r: &Value) {
    use Keyword::*;
    let i = idx(r);
    let n = name(r);
    let a = g.player(A);
    let b = g.player(B);
    let mut h = g.clone();
    let id = || find(g, n);
    let bear = || find(g, BEAR);
    let hand = |n| count(g, &a.hand, n);
    let token = |t, n, p, v| body(g, t, n, p, v);
    let nt = |t| tokens(g, t).len();
    let exile = |n| assert_eq!(count(g, &b.exile, n), 1);
    let equipped = |x| assert_eq!(g.obj(id()).attached_to, Some(x));
    let foe = |x| count(g, &b.graveyard, x);
    let mine = |x| count(g, &a.graveyard, x);
    let drain = |x| assert_eq!((a.life, b.life), (40 + x, 40 - x));
    let tap = |x| assert!(g.obj(x).tapped);
    let pump = |s| assert_eq!(stats(g, bear()), s);
    let follow = |h: &mut Game| play(h, &g.obj(a.hand[0]).card.name);
    let death = |h: &mut Game, x| target(h, B, "Murder", x);
    let drawn = |h: &Game| assert_eq!(count(h, &h.player(A).hand, "Plains"), 1);
    match i {
        7825 => {
            let t = token("Insect", 2, 1, 1);
            death(&mut h, t);
            assert_eq!((plus(&h, id()), h.player(B).life), (1, 39))
        }
        7826 => {
            let t = token("Harpy", 2, 1, 1);
            assert!(kw(g, t, Flying));
            next(&mut h);
            advance(&mut h, |s| {
                s.active == A && s.step == Step::Main1 && quiet(s)
            });
            assert_eq!(h.battlefield.len() + 1, g.battlefield.len())
        }
        7827 => assert!(kw(g, token("Bird", 1, 1, 1), Flying)),
        7828 => {
            assert_eq!(nt("Clue"), 1);
            assert_eq!(stats(g, find(g, FLY)), (2, 3))
        }
        7829 => {
            token("Ally", 1, 2, 2);
        }
        7830 | 7994 => assert_eq!(a.life, 43),
        7831 | 7875 | 7988 | 8070 => {
            let x = if i == 7831 { find(g, CH) } else { bear() };
            let k = match i {
                7875 => Menace,
                8070 => Indestructible,
                _ => DoubleStrike,
            };
            assert!(kw(g, x, k.clone()));
            next(&mut h);
            assert!(!kw(&h, x, k));
            if i == 7831 {
                attack(&mut h, id());
                assert!(kw(&h, x, DoubleStrike));
                next(&mut h);
                assert!(!kw(&h, x, DoubleStrike));
            }
        }
        7832 => {
            let x = token("Dryad", 1, 1, 1);
            next(&mut h);
            advance(&mut h, |s| {
                s.active == A && s.step == Step::Main1 && quiet(s)
            });
            submit(
                &mut h,
                Action::ActivateMana {
                    source: x,
                    index: 0,
                    color: None,
                },
            );
            advance(&mut h, quiet);
            assert_eq!(h.player(A).pool.total(), 2)
        }
        7833 | 7836 | 7864 | 7866 | 7890 | 7892 | 7897 | 7916 => {
            let (t, p, v, k) = match i {
                7833 => ("Robot", 3, 4, Some(Flying)),
                7836 => ("Thopter", 2, 1, Some(Flying)),
                7864 => ("Dwarf", 5, 1, Some(Trample)),
                7866 => ("Elf", 2, 3, Some(Reach)),
                7890 => ("Villain", 5, 4, Some(Menace)),
                7892 => ("Assassin", 2, 1, Some(Menace)),
                7897 => ("Ally", 2, 2, Some(FirstStrike)),
                _ => ("Ally", 2, 1, None),
            };
            let x = token(t, 1, p, v);
            equipped(x);
            if let Some(k) = k {
                assert!(kw(g, x, k))
            }
            if i == 7897 {
                next(&mut h);
                assert_eq!(stats(&h, x), (1, 1));
                assert!(!kw(&h, x, FirstStrike))
            }
        }
        7834 => {
            assert_eq!(plus(g, bear()), 2);
            pump((3, 3))
        }
        7835 => {
            assert_eq!(a.life, 44);
            assert_eq!(mine(n), 1)
        }
        7837 | 7853 => {
            follow(&mut h);
            assert!(h.obj(bear()).tapped)
        }
        7838 => {
            target(&mut h, A, "Murder", id());
            assert_eq!(count(&h, &h.player(A).graveyard, n), 1);
            target(&mut h, A, "Murder", find(g, "Shivan Dragon"));
            assert_ne!(find(&h, n), id())
        }
        7839 => {
            token("Ox", 1, 10, 10);
            attack(&mut h, id());
            assert_eq!(h.player(A).library.len(), 18)
        }
        7840 => {
            assert_eq!(nt("Clue"), 1);
            assert_eq!(stats(g, id()), (4, 3))
        }
        7841 => assert!(kw(g, token("Dragon", 1, 5, 5), Flying)),
        7842 => {
            let x = token("Pest", 1, 1, 1);
            death(&mut h, x);
            assert_eq!(h.player(A).life, 41)
        }
        7843 => {
            assert_eq!((nt("Clue"), mine(BEAR)), (4, 1));
            assert!(kw(g, id(), Menace));
            assert_eq!(stats(g, id()), (5, 5))
        }
        7844 | 7963 => {
            assert_eq!(foe(ELF), 1);
            assert_eq!(g.obj(bear()).damage, 1);
            if i == 7844 {
                pump((3, 3));
                assert!(kw(g, bear(), Trample))
            } else {
                pump((4, 4))
            }
        }
        7845 | 7846 | 7859 | 7871 | 7893 | 7952 | 7968 | 7977 | 8005 | 8006 | 8026 | 8044
        | 8064 | 8077 => {
            let x = match i {
                7846 => FOE,
                7871 => "Dauthi Slayer",
                8006 => ELF,
                _ => BEAR,
            };
            exile(x);
            target(
                &mut h,
                B,
                if g.is_creature(id()) {
                    "Murder"
                } else {
                    "Disenchant"
                },
                id(),
            );
            assert_eq!(h.obj(find(&h, x)).controller, B);
            assert!(h.player(B).exile.is_empty())
        }
        7847 => assert_eq!(plus(g, find(g, ROCK)) + plus(g, id()), 1),
        7848 => {
            token("Squid", 1, 1, 1);
        }
        7849 => assert_eq!(hand("Blighted Agent"), 1),
        7850 | 7868 | 7996 => {
            match i {
                7850 => {
                    drain(2);
                    assert_eq!(mine("Plains"), 1)
                }
                7868 => assert_eq!(count(g, &g.battlefield, "Plains"), 6),
                _ => assert_eq!((a.hand.len(), a.graveyard.len()), (2, 1)),
            };
            play(&mut h, "Shivan Dragon");
            assert_eq!(count(&h, &h.player(A).hand, n), 1)
        }
        7851 => {
            assert_eq!(nt("Treasure"), 1);
            assert_eq!(stats(g, find(g, CH)), (2, 2))
        }
        7852 => {
            assert_eq!(mine(n), 1);
            assert_eq!(hand(FOE) + hand(ELF) + hand(BEAR), 1)
        }
        7854 | 7976 => {
            let t = if i == 7854 {
                let c = token("Villain", 1, 2, 1);
                assert!(kw(g, c, Menace));
                c
            } else {
                token("Mercenary", 1, 1, 1)
            };
            death(&mut h, t);
            assert_eq!((h.player(A).life, h.player(B).life), (41, 39))
        }
        7855 => {
            follow(&mut h);
            assert_eq!((h.player(B).life, plus(&h, id())), (38, 1))
        }
        7856 => {
            assert_eq!(mine(BEAR) + mine(n), 1);
            drawn(g)
        }
        7857 => {
            assert_eq!(foe(BEAR), 1);
            assert_eq!(mine(ROCK), 1)
        }
        7858 => exile(ZOM),
        7860 => {
            assert_eq!(mine("Plains"), 1);
            assert_eq!(a.library.len(), 19)
        }
        7861 => {
            drop_land(&mut h);
            assert_eq!(h.player(A).life, 39);
            drawn(&h)
        }
        7862 => {
            pump((1, 1));
            target(&mut h, A, "Murder", bear());
            assert_eq!(count(&h, &h.player(A).hand, "Plains"), 0);
            assert_eq!(count(&h, &h.battlefield, "Plains"), 4)
        }
        7863 | 7986 => {
            assert_eq!(mine(ROCK), 0);
            find(g, ROCK);
        }
        7865 | 7880 | 7889 | 8052 | 8102 | 8103 => {
            follow(&mut h);
            drawn(&h);
            if i == 8052 {
                assert!(kw(&h, find(&h, FOE), Haste))
            }
        }
        7867 => {
            token("Mouse", 2, 1, 1);
        }
        7869 => {
            let x = token("Officer", 5, 1, 1);
            death(&mut h, x);
            assert_eq!(plus(&h, id()), 1)
        }
        7870 => {
            assert_eq!((a.life, b.life, foe(ELF)), (35, 35, 1));
            assert_eq!(plus(g, id()), 5);
            drawn(g)
        }
        7872 | 7884 | 7922 | 7987 | 8010 | 8018 => drawn(g),
        7873 => {
            token("Halfling", 2, 1, 1);
            assert_eq!(nt("Food"), 2)
        }
        7874 | 7878 => assert_eq!(nt("Clue"), 1),
        7876 | 7930 => {
            let x = find(g, "Blightbelly Rat");
            let k = if i == 7876 { Flying } else { Hexproof };
            assert!(kw(g, x, k.clone()));
            assert_eq!(stats(g, x), if i == 7876 { (3, 3) } else { (4, 4) });
            next(&mut h);
            assert!(!kw(&h, x, k))
        }
        7877 | 7941 | 7965 | 8020 | 8107 => {
            let x = if i == 7877 { find(g, FOE) } else { bear() };
            let base = if i == 7877 { 4 } else { 2 };
            assert_eq!(
                stats(g, x),
                match i {
                    8020 => (-1, 2),
                    8107 => (0, 2),
                    _ => (base - 1, base - 1),
                }
            );
            next(&mut h);
            assert_eq!(stats(&h, x), (base, base))
        }
        7879 => {
            assert_eq!(hand("Plains"), 2);
            play(&mut h, FLY);
            assert!(h.obj(bear()).tapped)
        }
        7881 => {
            assert_eq!(nt("Mutagen"), 1);
            follow(&mut h);
            assert_eq!(tokens(&h, "Mutagen").len(), 2)
        }
        7882 => {
            follow(&mut h);
            assert_eq!(plus(&h, id()), 1);
            attack(&mut h, id());
            advance(&mut h, |s| s.step == Step::Main2 && quiet(s));
            assert_eq!(tokens(&h, "Treasure").len(), 2)
        }
        7883 => {
            assert_eq!(nt("Lander"), 1);
            drop_land(&mut h);
            assert_eq!(stats(&h, id()), (7, 7));
            assert!(kw(&h, id(), Vigilance) && kw(&h, id(), Haste))
        }
        7885 => {
            token("Glimmer", 1, 1, 1);
        }
        7886 => {
            let x = find(g, "Mountain Goat");
            assert_eq!(g.obj(x).controller, A);
            assert!(!g.obj(x).tapped && kw(g, x, Haste));
            next(&mut h);
            assert_eq!(h.obj(x).controller, B)
        }
        7887 => {
            token("Goblin", 2, 1, 1);
            death(&mut h, id());
            body(&h, "Goblin", 4, 1, 1);
        }
        7888 | 7899 | 7915 | 8011 | 8076 => {
            follow(&mut h);
            assert_eq!(plus(&h, id()), 1);
            if i == 8011 {
                assert_eq!(tokens(&h, "Clue").len(), 1)
            }
        }
        7891 | 7943 => {
            assert_eq!(plus(g, id()), 1);
            follow(&mut h);
            assert_eq!(plus(&h, id()), 2)
        }
        7894 => {
            let x = token("Satyr", 1, 1, 1);
            target(&mut h, A, "Holy Strength", id());
            assert_eq!(stats(&h, x), (2, 1))
        }
        7895 => {
            assert_eq!(a.life, 39);
            drawn(g)
        }
        7896 => {
            pump((4, 3));
            drawn(g)
        }
        7898 => {
            assert_eq!(nt("Powerstone"), 1);
            tap(tokens(g, "Powerstone")[0]);
            death(&mut h, id());
            assert!(tokens(&h, "Powerstone").is_empty())
        }
        7900 => {
            token("Centaur", 2, 3, 3);
            assert!(tokens(g, "Centaur")
                .iter()
                .all(|&x| g.obj(x).controller == B))
        }
        7901 => {
            drop_land(&mut h);
            assert_eq!(h.player(A).graveyard.len(), 2)
        }
        7902 => {
            assert_eq!(a.life, 60);
            target(&mut h, B, "Disenchant", id());
            assert_eq!(h.player(A).life, 40)
        }
        7903 | 7969 => {
            equipped(bear());
            next(&mut h);
            cast(&mut h, B, ROCK, vec![]);
            let x = find(&h, ROCK);
            assert_eq!(h.obj(id()).attached_to, Some(x));
            if i == 7903 {
                assert_eq!(g.obj(bear()).controller, A);
                assert_eq!(h.obj(x).controller, A);
                assert_eq!(h.obj(bear()).controller, B)
            }
        }
        7904 => {
            assert_eq!(hand("Plains"), 2);
            assert_eq!(count(g, &a.exile, "Divination"), 1)
        }
        7905 | 8084 => {
            let p = if i == 7905 { 2 } else { 1 };
            let x = token("Army", 1, p, p);
            assert!(g.characteristics(x).types.has_subtype("Zombie"));
            assert_eq!(plus(g, x), p as u32);
            if i == 8084 {
                assert!(kw(g, x, Deathtouch))
            }
        }
        7906 => {
            equipped(bear());
            pump((4, 2));
            assert_eq!(
                a.counters.get(&CounterKind::Named("ENERGY".into())),
                Some(&2)
            )
        }
        7907 => {
            assert!(kw(g, id(), FirstStrike) && kw(g, id(), Haste));
            next(&mut h);
            assert!(!kw(&h, id(), FirstStrike) && !kw(&h, id(), Haste))
        }
        7908 => assert_eq!(hand("Plains"), 2),
        7909 | 8071 => {
            token("Mutant", 1, 2, 2);
        }
        7910 => {
            token("Elemental", 2, 1, 1);
        }
        7911 => {
            token("Treefolk", 1, 4, 4);
            assert_eq!(stats(g, id()), (4, 4))
        }
        7912 => {
            assert_eq!(plus(g, id()), 2);
            assert_eq!(a.library.len(), 19);
            find(g, "Holy Strength");
        }
        7913 => {
            token("Soldier", 1, 1, 1);
        }
        7914 => assert!(!g.battlefield.iter().any(|&x| g.obj(x).card.name == ROCK)),
        7917 => {
            assert_eq!((mine("Plains"), a.library.len()), (1, 19))
        }
        7918 => assert_eq!(plus(g, id()) as usize + nt("Soldier"), 2),
        7919 => {
            token("Zombie", 2, 3, 3);
        }
        7920 => assert_eq!(plus(g, id()), 1),
        7921 => {
            token("Spirit", 1, 2, 2);
        }
        7923 | 7945 | 8000 => assert_eq!(hand(ROCK), 1),
        7924 => {
            advance(&mut h, |s| s.step == Step::Main2 && quiet(s));
            body(&h, "Rat", 1, 1, 1);
            assert_eq!(count(&h, &h.player(B).exile, BEAR), 1)
        }
        7925 => {
            token("Wizard", 1, 1, 1);
        }
        7926 => {
            token("Hero", 1, 1, 1);
        }
        7927 => assert_eq!(a.pool.total(), 3),
        7928 => {
            assert_eq!((a.graveyard.len(), b.graveyard.len()), (1, 1));
            assert_eq!(hand(FLY) + hand(n) + mine(FLY) + mine(n), 1)
        }
        7929 => assert_eq!(nt("Treasure"), 1),
        7931 => {
            token("Merfolk", 1, 1, 1);
        }
        7932 => {
            assert_eq!(nt("Mutagen"), 1);
            attack(&mut h, id());
            assert_eq!(tokens(&h, "Mutagen").len(), 2)
        }
        7933 => {
            let x = tokens(g, "Mutant").into_iter().next().unwrap();
            assert_eq!(plus(g, x) + plus(g, id()), 1)
        }
        7934 => assert_eq!(nt("Treasure"), 1),
        7935 => {
            let x = *g
                .battlefield
                .iter()
                .find(|&&x| g.obj(x).token && g.obj(x).card.name.contains("Mutavault"))
                .unwrap();
            tap(x);
            assert!(g.obj(x).token)
        }
        7936 => {
            cast(&mut h, A, "Tome Scour", vec![Target::Player(A)]);
            assert_eq!(count(&h, &h.battlefield, n), 2);
            assert_eq!(h.player(A).graveyard.len(), 5)
        }
        7937 => tap(bear()),
        7938 => {
            follow(&mut h);
            assert_eq!(count(&h, &h.battlefield, CH), 2);
            assert_eq!(
                h.battlefield
                    .iter()
                    .filter(|&&x| h.obj(x).token && h.obj(x).card.name == CH)
                    .count(),
                1
            )
        }
        7939 => {
            target(&mut h, A, "Murder", bear());
            assert_eq!(h.obj(find(&h, BEAR)).controller, A)
        }
        7940 | 7997 | 8029 | 8042 | 8051 => {
            let goal = match i {
                7940 => "Teferi, Timebender",
                7997 => "Rowan, Fearless Sparkmage",
                8029 => "Sorin, Vampire Lord",
                8042 => "Huatli, Dinosaur Knight",
                _ => "Teferi, Timeless Voyager",
            };
            assert!(a.hand.is_empty());
            search(r, goal)
        }
        7942 => {
            token("Necron", 1, 2, 2);
        }
        7944 => {
            token("Construct", 1, 1, 1);
            target(&mut h, B, "Disenchant", id());
            body(&h, "Construct", 2, 1, 1);
        }
        7946 => {
            assert_eq!(b.life, 39);
            assert_eq!(a.library.len(), 20);
            assert_eq!(count(g, &a.library, ROCK), 1)
        }
        7947 => {
            token("Dinosaur", 1, 3, 3);
        }
        7948 => assert_eq!(foe("Mana Confluence"), 1),
        7949 => {
            follow(&mut h);
            assert_eq!(h.player(B).life, 39)
        }
        7950 => {
            let x = token("Soldier", 2, 1, 1);
            attack(&mut h, x);
            assert!(kw(&h, x, FirstStrike))
        }
        7951 => assert_eq!(plus(g, id()), 2),
        7953 => {
            assert_eq!(a.life, 42);
            follow(&mut h);
            assert_eq!(h.player(A).life, 45)
        }
        7954 | 7955 => {
            drawn(g);
            assert_eq!(a.library.len(), 19)
        }
        7956 => {
            drain(1);
            follow(&mut h);
            assert_eq!((h.player(A).life, h.player(B).life), (42, 38))
        }
        7957 | 8012 | 8043 | 8075 => {
            equipped(bear());
            pump(match i {
                7957 => (2, 4),
                8012 => (4, 3),
                8043 => (3, 4),
                _ => (3, 3),
            });
            assert!(!g.obj(bear()).tapped)
        }
        7958 => {
            follow(&mut h);
            assert_eq!(count(&h, &h.player(A).hand, BEAR), 1)
        }
        7959 => {
            assert_eq!(a.graveyard.len(), 3);
            death(&mut h, id());
            assert_eq!(count(&h, &h.player(A).exile, n), 1);
            assert_eq!(h.obj(*h.player(A).library.last().unwrap()).card.name, FOE)
        }
        7960 => drain(2),
        7961 => {
            assert_eq!(
                (a.graveyard.len(), a.hand.len(), a.library.len()),
                (2, 1, 17)
            );
            assert_eq!(hand("Plains") + hand("Forest"), 1)
        }
        7962 | 7974 | 8013 => assert_eq!(hand(BEAR), 1),
        7964 => {
            assert_eq!(mine(ZOM), 1);
            assert_eq!(b.life, 39)
        }
        7966 => {
            assert_eq!(mine(n), 1);
            assert!(kw(g, bear(), Shroud));
            next(&mut h);
            assert!(!kw(&h, bear(), Shroud))
        }
        7967 => {
            follow(&mut h);
            assert_eq!(count(&h, &h.player(A).exile, ELF), 1);
            target(&mut h, B, "Disenchant", id());
            find(&h, ELF);
        }
        7970 | 7991 => {
            if i == 7991 {
                pump((2, 4))
            };
            assert!(a.hand.is_empty());
            next(&mut h);
            assert_eq!(h.player(A).hand.len(), 1)
        }
        7971 => assert_eq!(foe(ROCK), 1),
        7972 => assert_eq!(hand("Mox Opal"), 1),
        7973 => {
            drop_land(&mut h);
            assert!(kw(&h, id(), Flying));
            assert_eq!(h.player(A).life, 41);
            next(&mut h);
            assert!(!kw(&h, id(), Flying))
        }
        7975 => {
            token("Wolf", 2, 2, 2);
            pump((4, 4))
        }
        7978 => {
            let x = find(g, "Fugitive Wizard");
            equipped(x);
            assert!(kw(g, x, Menace));
            assert_eq!(stats(g, x), (2, 1))
        }
        7979 => {
            assert_eq!(hand(FOE), 1);
            assert_eq!(plus(g, id()), 0);
            assert_eq!(a.graveyard.len(), 2)
        }
        7980 => {
            assert!(kw(g, id(), Haste));
            next(&mut h);
            assert!(!kw(&h, id(), Haste))
        }
        7981 => {
            assert_eq!((a.graveyard.len(), b.graveyard.len()), (1, 1));
            assert_eq!(hand(n) + hand(ZOM), 1)
        }
        7982 => {
            assert_eq!(a.life, 39);
            assert_eq!(foe("Prodigal Sorcerer"), 1)
        }
        7983 => {
            assert_eq!(hand("Bone Saw"), 1);
            assert!(kw(g, bear(), Vigilance) && kw(g, bear(), Trample))
        }
        7984 => assert!(kw(g, token("Cat", 2, 2, 2), Lifelink)),
        7985 => {
            equipped(bear());
            pump((4, 4));
            death(&mut h, bear());
            assert_eq!(
                h.obj(find(&h, n)).attached_to,
                Some(find(g, "Grizzly Bears"))
            )
        }

        7989 => {
            drop_land(&mut h);
            assert_eq!(stats(&h, bear()), (4, 2));
            next(&mut h);
            assert_eq!(stats(&h, bear()), (2, 2))
        }
        7990 => {
            let x = token("Dog", 1, 1, 1);
            attack(&mut h, id());
            assert_eq!(stats(&h, x), (3, 3));
            next(&mut h);
            assert_eq!(stats(&h, x), (1, 1));
        }
        7992 | 8090 | 8106 => {
            follow(&mut h);
            assert_eq!(
                stats(&h, id()),
                match i {
                    7992 => (2, 2),
                    8090 => (3, 3),
                    _ => (2, 2),
                }
            );
            if i == 8106 {
                assert!(kw(&h, id(), Lifelink))
            }
            next(&mut h);
            assert_eq!(stats(&h, id()), stats(g, id()))
        }
        7995 | 8004 => {
            assert_eq!(mine("Forest"), 1);
            id();
        }
        7998 | 8024 | 8028 | 8047 | 8056 => {
            tap(bear());
            next(&mut h);
            assert_eq!(h.obj(bear()).tapped, i != 8047)
        }
        7993 => {
            pump((4, 4));
            assert!(kw(g, token("Robot", 2, 1, 1), Flying))
        }
        7999 => {
            token("Boar", 1, 3, 1);
        }
        8001 => {
            follow(&mut h);
            assert_eq!(h.player(A).graveyard.len(), 2)
        }
        8002 => {
            let x = token("Zombie", 1, 2, 2);
            death(&mut h, x);
            next(&mut h);
            advance(&mut h, |s| {
                s.active == A && s.step == Step::Main1 && quiet(s)
            });
            assert_eq!(h.player(A).life, 39)
        }
        8003 => {
            let x = token("Elemental", 2, 1, 1);
            assert!(kw(g, x, Haste) && kw(g, id(), Haste));
            next(&mut h);
            assert!(!kw(&h, x, Haste))
        }
        8007 | 8031 => assert_eq!(count(g, &b.hand, ELF), 1),
        8008 => {
            pump((3, 4));
            assert!(kw(g, bear(), Vigilance) && kw(g, bear(), Lifelink));
            next(&mut h);
            assert!(!kw(&h, bear(), Lifelink))
        }
        8009 => {
            pump((3, 2));
            assert!(kw(g, bear(), Trample));
            drawn(g)
        }
        8014 => {
            follow(&mut h);
            assert_eq!(h.player(A).life, 41);
            advance(&mut h, |s| s.step == Step::Main2 && quiet(s));
            assert_eq!(plus(&h, find(&h, ROCK)), 2)
        }
        8015 => {
            assert_eq!(a.graveyard.len(), 3);
            token("Zombie", 1, 2, 2);
            attack(&mut h, id());
            assert_eq!(h.player(A).graveyard.len(), 6)
        }
        8016 | 8050 => {
            if i == 8050 {
                drop_land(&mut h)
            }
            for &x in &h.battlefield {
                if h.obj(x).controller == A && x != id() {
                    assert!(h.obj(x).tapped)
                }
            }
        }
        8017 => {
            assert_eq!(count(g, &g.battlefield, "Plains"), 4);
            assert_eq!(a.library.len(), 19);
            assert!(a.hand.is_empty() && a.graveyard.is_empty())
        }
        8019 => {
            follow(&mut h);
            body(&h, "Construct", 1, 3, 3);
        }
        8021 => assert_eq!(foe(ELF), 1),
        8022 => {
            let x = token("Human", 1, 1, 1);
            assert_eq!(g.obj(x).controller, B);
            death(&mut h, x);
            assert_eq!(plus(&h, id()), 1)
        }
        8023 => assert_eq!(foe(ZOM), 1),
        8025 => {
            let act = g
                .legal_actions_of_card(A, a.graveyard[0])
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            submit(&mut h, act);
            advance(&mut h, quiet);
            assert_eq!(h.player(A).hand.len(), 2);
            assert_eq!(count(&h, &h.player(A).exile, "Divination"), 1)
        }
        8027 => {
            assert_eq!(nt("Treasure"), 1);
            tap(tokens(g, "Treasure")[0])
        }
        8030 | 8094 | 8097 => {
            assert_eq!(plus(g, bear()), 1);
            assert_eq!(plus(g, find(g, ROCK)), 1)
        }
        8032 => {
            assert_eq!(foe(ELF), 1);
            assert_eq!(nt("Treasure"), 1)
        }
        8033 => {
            tap(bear());
            assert_eq!(g.obj(bear()).counters.len(), 1);
            next(&mut h);
            assert!(h.obj(bear()).tapped);
            assert!(h.obj(bear()).counters.is_empty())
        }
        8034 => {
            assert_eq!(foe(BEAR), 1);
            death(&mut h, id());
            assert_eq!(
                (h.player(A).library.len(), h.player(B).library.len()),
                (19, 19)
            )
        }
        8035 => {
            assert_eq!(plus(g, id()), 5);
            drawn(g);
            assert_eq!(a.library.len(), 14);
            assert_eq!(count(g, &g.battlefield, "Plains"), 8)
        }
        8036 | 8072 => {
            equipped(bear());
            pump(if i == 8036 { (3, 2) } else { (3, 3) });
            let k = if i == 8036 { FirstStrike } else { DoubleStrike };
            assert!(kw(g, bear(), k.clone()));
            next(&mut h);
            assert!(!kw(&h, bear(), k))
        }
        8037 => {
            token("Squirrel", 1, 1, 1);
            death(&mut h, bear());
            assert_eq!(count(&h, &h.player(A).hand, n), 1)
        }
        8038 | 8046 | 8061 | 8067 => {
            pump(match i {
                8038 => (3, 3),
                8046 => (3, 2),
                8061 => (4, 2),
                _ => (4, 3),
            });
            if i != 8061 {
                assert!(kw(
                    g,
                    bear(),
                    if i == 8046 { Deathtouch } else { Vigilance }
                ))
            }
            next(&mut h);
            assert_eq!(stats(&h, bear()), (2, 2));
            if i == 8046 {
                assert!(!kw(&h, bear(), Deathtouch));
                attack(&mut h, id());
                assert_eq!(stats(&h, bear()), (3, 2));
                assert!(kw(&h, bear(), Deathtouch));
                assert_eq!(stats(&h, id()), (4, 4));
                next(&mut h);
                assert!(!kw(&h, bear(), Deathtouch));
                assert_eq!(stats(&h, bear()), (2, 2));
            }
        }
        8039 => {
            pump((3, 3));
            assert!(kw(g, bear(), Hexproof));
            next(&mut h);
            assert!(!kw(&h, bear(), Hexproof))
        }
        8040 => assert_eq!(hand(CH), 1),
        8041 => {
            assert_eq!(foe(ELF), 1);
            assert_eq!(g.obj(id()).damage, 1)
        }
        8045 => {
            target(&mut h, B, "Disenchant", id());
            let rock = h.player(A).hand[0];
            submit(&mut h, Action::cast(rock, vec![]));
            advance(&mut h, |s| {
                s.stack.iter().any(|x| s.obj(x.source).card.name == n)
            });
            advance(&mut h, quiet);
            assert_eq!(h.obj(find(&h, n)).attached_to, Some(find(&h, ROCK)));
            assert_eq!(stats(&h, find(&h, ROCK)), (2, 3))
        }
        8048 => {
            target(&mut h, A, "Holy Strength", bear());
            drawn(&h)
        }
        8049 => assert_eq!(hand("Divination"), 1),
        8053 => {
            assert_eq!(plus(g, bear()), 2);
            assert_eq!(plus(g, find(g, ROCK)), 2)
        }
        8054 => {
            assert_eq!(nt("Merfolk"), 1);
            let x = tokens(g, "Merfolk")[0];
            assert!(matches!(
                g.obj(x).card.name.as_str(),
                "Judge of Currents"
                    | "Merrow Reejerey"
                    | "Lord of Atlantis"
                    | "Merfolk Sovereign"
                    | "Sygg, River Guide"
                    | "Kumena, Tyrant of Orazca"
            ))
        }
        8055 => {
            token("Knight", 1, 1, 1);
            next(&mut h);
            advance(&mut h, |s| {
                s.active == A && s.step == Step::Main1 && quiet(s)
            });
            assert_eq!(plus(&h, id()), 1)
        }
        8057 => {
            let x = token("Thopter", 1, 1, 1);
            assert!(kw(g, x, Haste) && kw(g, x, Flying))
        }
        8058 => drain(1),
        8059 => {
            pump((5, 2));
            assert_eq!(g.obj(bear()).damage, 1);
            assert!(kw(g, bear(), Trample))
        }
        8060 => assert_eq!((b.graveyard.len(), b.life), (1, 39)),
        8062 => {
            follow(&mut h);
            assert_eq!(h.player(A).life, 43)
        }
        8063 => {
            assert_eq!(foe(ELF), 1);
            assert_eq!(mine(ROCK), 1)
        }

        8065 => assert_eq!(foe(FOE), 1),
        8066 => assert_eq!(
            (a.hand.len(), a.graveyard.len(), a.library.len()),
            (3, 1, 17)
        ),
        8068 => assert_eq!(b.life, 37),
        8069 => {
            pump((3, 3));
            assert!(!g.obj(bear()).tapped && kw(g, bear(), Vigilance))
        }
        8073 => {
            let x = find(g, ROCK);
            assert_eq!(stats(g, x), (4, 4));
            death(&mut h, id());
            assert_eq!(stats(&h, x), (1, 1))
        }
        8074 => {
            assert_eq!(g.seat.initiative, Some(A));
            attack(&mut h, bear());
            body(&h, "Soldier", 2, 1, 1);
            assert!(tokens(&h, "Soldier").iter().all(|&x| h.obj(x).tapped))
        }
        8078 => {
            token("Elemental", 1, 2, 2);
            attack(&mut h, id());
            body(&h, "Elemental", 2, 3, 3);
        }
        8079 => {
            assert_eq!(foe(ELF), 1);
            pump((1, 1));
            assert_eq!(nt("Treasure"), 1);
            tap(tokens(g, "Treasure")[0])
        }
        8080 => assert_eq!(mine(BEAR) + mine(n), 1),
        8081 => {
            assert_eq!(plus(g, find(g, CH)), 1);
            assert_eq!(plus(g, find(g, "Merfolk of the Pearl Trident")), 1)
        }
        8082 => {
            token("Mite", 3, 1, 1);
        }
        8083 => {
            assert_eq!(count(g, &a.exile, BEAR), 1);
            next(&mut h);
            find(&h, BEAR);
        }
        8085 => assert_eq!(b.life, 40),
        8086 => assert_eq!(mine(ROCK), 1),
        8087 => {
            assert_eq!(mine(ROCK), 1);
            id();
        }
        8088 => {
            pump((3, 3));
            assert!(kw(g, bear(), Haste));
            assert!(!h.can_block(find(g, FOE), bear()))
        }
        8089 => {
            follow(&mut h);
            let x = find(&h, CH);
            assert_eq!(plus(&h, x), 1);
            assert!(kw(&h, x, Haste));
            next(&mut h);
            assert!(!kw(&h, x, Haste))
        }
        8091 => {
            assert_eq!(hand(BEAR), 1);
            play(&mut h, ROCK);
            assert!(h.obj(bear()).tapped)
        }
        8092 => {
            follow(&mut h);
            assert_eq!((h.player(A).life, h.player(B).life), (41, 39))
        }
        8093 => assert_eq!(a.life, 45),
        8095 => {
            follow(&mut h);
            assert_eq!(h.player(B).life, 35)
        }
        8096 => {
            let t = token("Soldier", 2, 1, 1);
            death(&mut h, t);
            next(&mut h);
            assert_eq!(tokens(&h, "Food").len(), 1)
        }
        8098 => {
            assert_eq!(a.graveyard.len(), 3);
            assert_eq!(foe(BEAR), 1)
        }
        8099 => {
            token("Elemental", 2, 1, 1);
        }
        8100 => {
            assert_eq!(hand("Stormfront Pegasus"), 1);
            attack(&mut h, id());
            assert_eq!(count(&h, &h.player(A).hand, "Stormfront Pegasus"), 2)
        }
        8101 => {
            follow(&mut h);
            body(&h, "Insect", 1, 1, 1);
        }
        8104 => assert_eq!(b.graveyard.len(), 1),
        8105 => {
            follow(&mut h);
            assert_eq!(plus(&h, id()), 1);
            assert_eq!(plus(&h, find(&h, CH)), 1)
        }
        8108 => {
            assert_eq!(plus(g, id()), 5);
            drawn(g);
            assert_eq!(b.life, 35)
        }
        _ => panic!("unbound {n}"),
    }
}
fn search(r: &Value, goal: &str) {
    let mut db = practice::catalog_db(&[]);
    if db.script_text(goal).is_none() {
        db.add_custom_card(&format!(
            "Name:{goal}\nManaCost:4 W\nTypes:Legendary Planeswalker {}\nLoyalty:4",
            goal.split(',').next().unwrap()
        ));
    }
    let mut fx = r["fixture"].clone();
    fx["players"][0]["library"] = json!([goal, "Forest"]);
    let mut g = mtg_engine::scenario::build(&mut db, &serde_json::from_value(fx).unwrap()).unwrap();
    play(&mut g, name(r));
    assert_eq!(count(&g, &g.player(A).hand, goal), 1)
}
fn specialize(row: &Value) {
    let mut db = practice::catalog_db(&[]);
    let n = name(row);
    for (code, land) in ["W", "U", "B", "R", "G"]
        .into_iter()
        .zip(["Plains", "Island", "Swamp", "Mountain", "Forest"])
    {
        let mut fx = row["fixture"].clone();
        let a = &mut fx["players"][0];
        a["graveyard"] = json!([]);
        a["hand"] = json!([n, land]);
        a["battlefield"] = json!(vec!["Plains"; 8]);
        let mut h =
            mtg_engine::scenario::build(&mut db, &serde_json::from_value(fx).unwrap()).unwrap();
        let card = h.player(A).hand[0];
        submit(&mut h, Action::cast(card, vec![]));
        advance(&mut h, quiet);
        let id = find(&h, n);
        let action = h
            .legal_actions_of_card(A, id)
            .into_iter()
            .find(|a| matches!(a, Action::Activate { .. }))
            .unwrap();
        submit(&mut h, action);
        advance(&mut h, quiet);
        let face = practice::specialized(&h.obj(id).card.name).unwrap();
        assert_eq!(face.base, n);
        assert_eq!(face.state, format!("Specialize{code}"));
        assert!(face.zh.chars().any(|c| ('一'..='龥').contains(&c)));
        assert_eq!(count(&h, &h.player(A).graveyard, land), 1);
        assert_eq!(stats(&h, id), (4, 4));
        target(&mut h, B, "Murder", id);
        let returned = find(&h, BEAR);
        match code {
            "W" => assert_eq!(stats(&h, returned), (1, 1)),
            "U" => assert!(kw(&h, body(&h, "Faerie", 2, 1, 1), Keyword::Flying)),
            "B" => assert!(kw(&h, body(&h, "Skeleton", 1, 4, 1), Keyword::Menace)),
            "R" => {
                body(&h, "Soldier", 3, 1, 1);
            }
            "G" => {
                body(&h, "Boar", 2, 2, 2);
            }
            _ => unreachable!(),
        }
    }
}
