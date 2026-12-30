//! Batch 190. Replay the cast and all prompt choices before exercising the trigger.
use crate::practice::{self, Selection};
use mtg_engine::{
    card::{CounterKind, Keyword},
    Action, Decision, Game, ObjectId, PlayerId, Step, Target,
};
use serde_json::{json, Value};
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const BE: &str = "Runeclaw Bear";
const BA: &str = "Rumbling Baloth";
const CW: &str = "Storm Crow";
const WI: &str = "Fugitive Wizard";
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .unwrap_or_else(|| panic!("missing {n} on board"))
}
fn count(g: &Game, v: &[ObjectId], n: &str) -> usize {
    v.iter().filter(|&&id| g.obj(id).card.name == n).count()
}
fn tok(g: &Game, n: &str) -> usize {
    g.battlefield
        .iter()
        .filter(|&&id| {
            g.obj(id).controller == A
                && g.obj(id).token
                && g.characteristics(id).types.has_subtype(n)
        })
        .count()
}
fn kw(g: &Game, id: ObjectId, k: Keyword) -> bool {
    assert!(g.battlefield.contains(&id));
    g.card_view(id).keywords.contains(&k)
}
fn power(g: &Game, id: ObjectId) -> i32 {
    assert!(g.battlefield.contains(&id));
    g.card_view(id).power.unwrap()
}
fn plus(g: &Game, id: ObjectId) -> i32 {
    *g.obj(id).counters.get(&CounterKind::P1P1).unwrap_or(&0)
}
fn ready(g: &Game) -> bool {
    matches!(g.pending(), Decision::Priority { .. })
        && g.stack.is_empty()
        && g.cast_window().is_none()
}
fn submit(g: &mut Game, a: Action) {
    let p = g.pending().player().unwrap();
    g.submit(p, a.clone())
        .unwrap_or_else(|e| panic!("bad {a:?}, {e:?}"));
}
pub(super) fn prepare(g: &mut Game, row: &Value) {
    if matches!(row["trigger_idx"].as_u64().unwrap(), 72 | 73 | 75 | 76) {
        g.seat.commanders.push((A, find(g, "Tuktuk the Explorer")))
    }
    if row["trigger_idx"] == 7 {
        let t = find(g, BA);
        std::sync::Arc::make_mut(&mut g.objects[t.0 as usize]).tapped = true;
    }
}
pub(super) fn activate(_: Game, row: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    branch(row, frames, replies);
}
pub(crate) fn branch(row: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    use super::super::{card, views, LibraryMemory};
    use practice::Answer;
    let n = row["name"].as_str().unwrap();
    let key = row["key"].as_str().unwrap();
    let p = practice::printing_by_key(key);
    let Some(mode) = p
        .script
        .lines()
        .filter_map(|l| l.strip_prefix("K:")?.split_once(':').map(|(k, _)| k))
        .find(|&k| {
            matches!(
                k,
                "Morph" | "Disguise"
                    | "Suspend"
                    | "Plot"
                    | "Foretell"
                    | "Blitz"
                    | "Surge"
                    | "Dash"
                    | "Evoke"
                    | "Impending"
                    | "Kicker"
                    | "Offspring"
                    | "Warp"
                    | "Sneak"
                    | "Emerge"
                    | "Cycling"
                    | "TypeCycling"
                    | "Embalm"
                    | "Unearth"
                    | "Encore"
                    | "Madness"
            )
        })
    else {
        return;
    };
    let gy = matches!(mode, "Embalm" | "Unearth" | "Encore");
    let mut field = vec![BE, "Memnite"];
    for land in ["Plains", "Swamp", "Forest", "Island", "Mountain"] {
        field.extend([land; 4])
    }
    let mut hand = if gy { vec![] } else { vec![n] };
    if mode == "Madness" {
        field.push("Pulsating Illusion")
    }
    if mode == "Surge" {
        hand.push("Memnite")
    }
    if n == "Grief" {
        hand.extend(["Street Wraith", "Walking Corpse"])
    }
    let fx = json!({"name":"stride-branch","players":[{"hand":hand,"battlefield":field,"graveyard":if gy{vec![n]}else{vec![]},"library":vec!["Plains";12]},{"hand":["Murder","Shock"],"battlefield":[BA,"Swamp"],"library":vec!["Island";12]}],"start":{"turn":4,"phase":"main1","active":0}});
    let mut db = practice::catalog_db(&[]);
    let mut g = mtg_engine::scenario::build(&mut db, &serde_json::from_value(fx).unwrap()).unwrap();
    let mut r = Run::new(row["trigger_idx"].as_u64().unwrap_or(1000));
    let id = if gy {
        g.player(A).graveyard[0]
    } else {
        g.player(A).hand[0]
    };
    if mode == "Surge" {
        r.cast(&mut g, A, "Memnite", None)
    }
    if mode == "Sneak" {
        let bear = find(&g, BE);
        r.attack(&mut g, A, bear);
        r.phase(&mut g, A, Step::DeclareBlockers);
    }
    let window = |g: &mut Game, r: &mut Run| {
        r.until(g, |x| x.cast_window().is_some());
        let m = practice::menu(g, &Selection::default(), false).unwrap();
        assert_eq!(m.kind, "InputConfirm");
        let act = practice::bot(g, A);
        assert!(matches!(act, Action::Cast { .. }));
        assert!(m
            .choices
            .iter()
            .any(|c| c.key == "yes" && matches!(&c.answer,Answer::Submit(a) if *a==act)));
        assert!(m
            .choices
            .iter()
            .any(|c| c.key == "no" && matches!(&c.answer, Answer::Submit(Action::Pass))));
        let mut declined = g.clone();
        submit(&mut declined, Action::Pass);
        r.settle(&mut declined);
        assert_eq!(
            count(
                &declined,
                if mode == "Madness" {
                    &declined.player(A).graveyard
                } else {
                    &declined.player(A).exile
                },
                n
            ),
            1
        );
        submit(g, act);
        r.settle(g);
        find(g, n);
    };
    if mode == "Madness" {
        let c = find(&g, "Pulsating Illusion");
        let a = g
            .legal_actions_of_card(A, c)
            .into_iter()
            .find(|a| matches!(a, Action::Activate { .. }))
            .unwrap();
        submit(&mut g, a);
        window(&mut g, &mut r);
        return;
    }
    let mut ids = practice::Printings::default();
    ids.set_fixture(id, key);
    let mem = LibraryMemory::default();
    let mut sel = Selection::default();
    let needle = format!("card:{}", id.0 + 1);
    for step in 0..2 {
        let m = practice::menu(&g, &sel, false).unwrap();
        let special = |a: &Action| match a {
            Action::Activate { source, .. } => *source == id,
            Action::Cast { card, choices: v } => {
                *card == id
                    && (v.alt.is_some() || v.kicked || v.face_down || !v.optional_costs.is_empty())
            }
            _ => false,
        };
        let pos = m
            .choices
            .iter()
            .position(|c| {
                if step == 0 {
                    c.key == needle
                } else {
                    matches!(&c.answer,Answer::Submit(a) if special(a))
                }
            })
            .unwrap_or_else(|| {
                panic!(
                    "{n} {step}: {:?}",
                    m.choices.iter().map(|x| &x.label).collect::<Vec<_>>()
                )
            });
        if step == 1 && (mode == "Emerge" || n == "Grief") {
            assert_eq!(
                m.choices
                    .iter()
                    .filter(|c| matches!(&c.answer,Answer::Submit(a) if special(a)))
                    .count(),
                2,
                "{n} payment choices"
            );
        }
        let seq = frames.len() + 1;
        let mut view = views(&g, &ids, &mem, "Constructed", 1, true, &sel).remove(0);
        let options = m
            .choices
            .iter()
            .map(|c| {
                let mut o = json!({"id":c.key,"label":c.label});
                if step == 1 {
                    match &c.answer {
                        Answer::Submit(Action::Activate { .. }) => {
                            o["faceKind"] = json!("activation")
                        }
                        Answer::Submit(a) if special(a) => o["faceKind"] = json!("alternative"),
                        Answer::Submit(Action::Cast { .. }) => {
                            o["castingFace"] = card(&g, &ids, &g.card_view_for(id, A), "Hand")
                        }
                        _ => {}
                    }
                }
                o
            })
            .collect::<Vec<_>>();
        let mut req = json!({"seat":1,"playerSeat":1,"kind":m.kind,"message":m.message,"options":options,"requestId":seq});
        if step == 1 {
            req["sourceCardId"] = json!(id.0 + 1);
            req["sourceCard"] = card(&g, &ids, &g.card_view_for(id, A), "Hand");
        }
        let op = if step == 1 {
            "mode"
        } else if gy {
            "target"
        } else {
            "cast"
        };
        view["request"] = req;
        view["awaitingInput"] = json!(true);
        frames.push(json!({"seq":seq,"name":n,"result":{"view":view,"index":pos,"key":key,"option":m.choices[pos].key,"operation":op}}));
        if let Some(v) = replies.get(seq - 1) {
            assert_eq!(v["name"], n);
            assert_eq!(v["seq"], seq);
            assert_eq!(v["key"], key);
            assert_eq!(v["error"], "");
            assert_eq!(v["calls"], 1);
            assert_eq!(v["index"], pos);
        }
        match m.choices[pos].answer.clone() {
            Answer::HandMenu(Some(s)) => {
                assert_eq!(s, id);
                sel.hand_menu = Some(s)
            }
            Answer::Submit(a) => {
                assert!(special(&a), "{n} {a:?}");
                submit(&mut g, a);
                r.settle(&mut g);
                match mode {
                    "Emerge" => {
                        // Mockery's cast trigger also destroys the surviving
                        // Memnite when the Bear paid for emerge.
                        let lost_artifact = n == "Mockery of Nature"
                            && count(&g,&g.player(A).graveyard,BE)==1;
                        assert_eq!(
                            count(&g, &g.player(A).graveyard, BE)
                                + count(&g, &g.player(A).graveyard, "Memnite"),
                            1 + usize::from(lost_artifact)
                        );
                        find(&g, n);
                    }
                    "Offspring" => {
                        assert_eq!(count(&g, &g.battlefield, n), 2);
                        assert_eq!(tok(&g, match n {
                            "Starscape Cleric" => "Bat",
                            "Pawpatch Recruit" | "Warren Warleader" => "Rabbit",
                            "Finch Formation" => "Bird",
                            "Agate Instigator" | "Iridescent Vinelasher" => "Lizard",
                            "Coruscation Mage" => "Otter",
                            _ => "Mouse",
                        }), 1);
                    }
                    "Suspend" => window(&mut g, &mut r),
                    "Plot" | "Foretell" | "Warp" => {
                        r.next(&mut g);
                        let c = *g
                            .player(A)
                            .exile
                            .iter()
                            .find(|&&c| g.obj(c).card.name == n)
                            .unwrap();
                        let menu = practice::menu(&g, &Selection::default(), false).unwrap();
                        let a = menu
                            .choices
                            .iter()
                            .find_map(|o| match &o.answer {
                                Answer::Submit(a @ Action::Cast { card, .. }) if *card == c => {
                                    Some(a.clone())
                                }
                                _ => None,
                            })
                            .expect(n);
                        submit(&mut g, a);
                        r.settle(&mut g);
                        find(&g, n);
                    }
                    "Sneak" => {
                        let t = find(&g, n);
                        assert!(g.obj(t).tapped);
                        assert_eq!(count(&g, &g.player(A).hand, BE), 1);
                    }
                    "Morph" | "Disguise" => {
                        let t = find(&g, n);
                        assert!(g.obj(t).form.face_down);
                        let m = practice::menu(&g, &Selection::default(), false).unwrap();
                        let a = m
                            .choices
                            .iter()
                            .find_map(|c| match &c.answer {
                                Answer::Submit(a @ Action::Activate { source, .. })
                                    if *source == t =>
                                {
                                    Some(a.clone())
                                }
                                _ => None,
                            })
                            .expect(n);
                        submit(&mut g, a);
                        r.settle(&mut g);
                        assert!(!g.obj(t).form.face_down);
                    }
                    // Offalsnout can target itself after the evoke sacrifice.
                    "Evoke" if n == "Offalsnout" => {
                        assert_eq!(count(&g, &g.player(A).exile, n), 1)
                    }
                    "Cycling" | "TypeCycling" | "Evoke" => {
                        assert_eq!(count(&g, &g.player(A).graveyard, n), 1)
                    }
                    "Embalm" | "Encore" => assert!(g.obj(find(&g, n)).token),
                    "Dash" | "Blitz" | "Unearth" => assert!(kw(&g, find(&g, n), Keyword::Haste)),
                    _ => {
                        find(&g, n);
                    }
                }
                return;
            }
            _ => panic!("invalid branch {n}"),
        }
    }
    panic!("missing {n}")
}
pub(super) fn pick(
    _g: &Game,
    _row: &Value,
    _m: &practice::Menu,
    _sel: &Selection,
) -> Option<usize> {
    None
}
pub(super) fn resolved(g: &Game, row: &Value) {
    let n = row["name"].as_str().unwrap();
    if !g.battlefield.iter().any(|&x| g.obj(x).card.name == n) {
        assert!(
            matches!(
                row["trigger_idx"].as_u64().unwrap(),
                10 | 27 | 33 | 69 | 102 | 110 | 112
            ),
            "unexpected moved source {n}"
        );
        assert!(
            g.player(A)
                .hand
                .iter()
                .chain(&g.player(A).graveyard)
                .chain(&g.player(A).exile)
                .any(|&x| g.obj(x).card.name == n),
            "missing {n}"
        );
        return;
    }
    let id = find(g, n);
    assert_eq!(g.obj(id).controller, A);
    assert!(g.obj(id).moved_from.is_some());
}
struct Run {
    i: u64,
    target: Option<Target>,
    arr: Vec<usize>,
    picks: usize,
}
impl Run {
    fn new(i: u64) -> Self {
        Self {
            i,
            target: None,
            arr: vec![],
            picks: 0,
        }
    }
    fn idle(&mut self, g: &mut Game) {
        let p = g.pending().player().unwrap();
        let bot = || {
            let a = practice::bot(g, p);
            g.check_action(p, &a).unwrap();
            a
        };
        let a = match g.pending() {
            Decision::Priority { .. } if g.cast_window().is_some() => g
                .legal_actions(p)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap_or_else(|| panic!("missing cast window action: {:?}", g.cast_window())),
            Decision::Priority { .. } => Action::Pass,
            Decision::DeclareAttackers { .. } | Decision::DeclareBlockers { .. } => {
                mtg_engine::scenario::default_answer(g).unwrap().1
            }
            Decision::Arrange { cards, .. } => {
                self.arr.push(cards.len());
                bot()
            }
            Decision::PickTargets { options, max, .. } if p == A => {
                let ai = bot();
                self.picks += 1;
                if let Some(t) = self.target.filter(|x| options.contains(x)) {
                    Action::PickTargets { targets: vec![t] }
                } else if matches!(self.i, 7 | 46 | 111 | 112 | 123 | 124 | 137) {
                    Action::PickTargets {
                        targets: options.into_iter().take(max).collect(),
                    }
                } else {
                    ai
                }
            }
            Decision::PickCards { options, max, .. }
                if p == A
                    && matches!(
                        self.i,
                        5 | 10
                            | 14
                            | 16
                            | 21
                            | 27
                            | 33
                            | 39
                            | 41
                            | 45
                            | 50
                            | 65
                            | 69
                            | 74
                            | 98
                            | 102
                            | 137
                            | 150
                            | 111
                    ) =>
            {
                let mut cards = options;
                cards.sort_by_key(|&x| {
                    g.obj(x).card.name
                        != match self.i {
                            27 => CW,
                            21 => "Bone Saw",
                            33 | 69 => "Forest",
                            _ => WI,
                        }
                });
                cards.truncate(max);
                Action::PickCards { cards }
            }
            Decision::PickOptions { options, .. }
                if p == A && self.i == 20 && options.len() == 3 =>
            {
                Action::PickOptions { picks: vec![1] }
            }
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::PayCost,
                ..
            } if p == A => Action::yes(!matches!(
                self.i,
                9 | 15 | 22 | 42 | 64 | 66 | 95 | 97 | 103
            )),
            Decision::PickOptions { min, max, .. }
                if p == A && self.i == 138 && min == 2 && max == 2 =>
            {
                Action::PickOptions { picks: vec![2, 3] }
            }
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::Optional,
                ..
            } if p == A => Action::PickOptions { picks: vec![0] },
            _ => bot(),
        };
        submit(g, a);
    }
    fn until(&mut self, g: &mut Game, done: impl Fn(&Game) -> bool) {
        for _ in 0..200 {
            if done(g) {
                return;
            }
            self.idle(g)
        }
        panic!("stalled {:?}", g.pending())
    }
    fn settle(&mut self, g: &mut Game) {
        self.until(g, ready)
    }
    fn phase(&mut self, g: &mut Game, p: PlayerId, s: Step) {
        self.until(g, |g| g.active == p && g.step == s && ready(g))
    }
    fn next(&mut self, g: &mut Game) {
        self.phase(g, B, Step::Main1);
        self.phase(g, A, Step::Main1);
    }
    fn attack(&mut self, g: &mut Game, p: PlayerId, id: ObjectId) {
        self.until(g, |g| {
            g.active == p && matches!(g.pending(), Decision::DeclareAttackers { .. })
        });
        assert!(g.attack_candidates().contains(&id));
        submit(
            g,
            Action::DeclareAttackers {
                attackers: vec![(id, Target::Player(if p == A { B } else { A }))],
            },
        );
        self.settle(g);
    }
    fn hit(&mut self, g: &mut Game, id: ObjectId) {
        self.attack(g, A, id);
        self.phase(g, A, Step::Main2);
    }
    fn cast(&mut self, g: &mut Game, p: PlayerId, name: &str, t: Option<Target>) {
        if g.pending().player() != Some(p) {
            submit(g, Action::Pass)
        }
        let card = *g
            .player(p)
            .hand
            .iter()
            .find(|&&x| g.obj(x).card.name == name)
            .expect(name);
        submit(g, Action::cast(card, t.into_iter().collect()));
        self.settle(g);
    }
    fn use_card(&mut self, g: &mut Game, id: ObjectId, target: Option<Target>) {
        let aa = g.legal_actions(A);
        let action = aa
            .iter()
            .find(|a| match a {
                Action::Activate {
                    source, choices, ..
                } => {
                    *source == id
                        && target.is_none_or(|t| choices.targets.iter().flatten().any(|&x| x == t))
                }
                Action::ActivateMana { source, .. } => *source == id && target.is_none(),
                _ => false,
            })
            .unwrap_or_else(|| panic!("missing action for {target:?} {aa:?}"));
        submit(g, action.clone());
        self.settle(g)
    }
}
pub(super) fn check(mut g: Game, row: &Value) {
    // The client and the independent trigger run must describe the same initial position.
    let i = row["trigger_idx"].as_u64().unwrap();
    let n = row["name"].as_str().unwrap();
    let card = g.player(A).hand[0];
    prepare(&mut g, row);
    let ai = practice::bot(&g, A);
    assert!(
        matches!(ai,Action::Cast{card:id,..}if card==id),
        "expected cast got {ai:?}"
    );
    submit(&mut g, ai);
    let mut r = Run::new(i);
    if matches!(i, 112 | 110 | 15 | 94 | 137) {
        r.target = Some(Target::Object(find(&g, BA)))
    }
    if matches!(i, 33 | 69) {
        r.target = Some(Target::Object(g.battlefield[0]))
    }
    if matches!(i, 90 | 150) {
        r.target = Some(Target::Player(B))
    }
    if i == 27 {
        r.target = Some(Target::Object(find(&g, CW)))
    }
    if i == 9 || i == 40 {
        r.target = Some(Target::Object(find(&g, "Swamp")))
    }
    r.settle(&mut g);
    resolved(&g, row);
    let id = g
        .battlefield
        .iter()
        .chain(&g.player(A).hand)
        .chain(&g.player(A).graveyard)
        .chain(&g.player(A).exile)
        .find(|&&id| g.obj(id).card.name == n)
        .copied()
        .unwrap();
    assert_ne!(id, card);
    effect(g, row, i, n, id, r);
}
fn effect(mut g: Game, _row: &Value, i: u64, n: &str, id: ObjectId, mut r: Run) {
    let obj = |id| Some(Target::Object(id));
    let opp = Some(Target::Player(B));
    let card = |g: &Game| count(g, &g.player(A).graveyard, n);
    let hand = |g: &Game| g.player(A).hand.len();
    let lib = |g: &Game| g.player(A).library.len();
    let own = |g: &Game| g.player(A).life;
    let life = |g: &Game| g.player(B).life;
    let token = |g: &Game, t: &str| {
        assert_eq!(tok(g, t), 1, "{n} should create {t}");
        *g.battlefield
            .iter()
            .find(|&&id| g.obj(id).token && g.characteristics(id).types.has_subtype(t))
            .unwrap()
    };
    let kill = |g: &mut Game, r: &mut Run, t| r.cast(g, B, "Murder", obj(t));
    let ctr = |g: &Game| g.obj(id).counters.values().sum::<i32>();
    let turns = |g: &mut Game, r: &mut Run| r.phase(g, B, Step::Main1);
    let extra = match i {
        1 => {
            assert_eq!(g.player_counter(A, &CounterKind::Named("ENERGY".into())), 1);
            true
        }
        0 => {
            assert_eq!(count(&g, &g.player(B).hand, BA), 1);
            assert_eq!(
                g.battlefield.iter().filter(|&&c| g.obj(c).tapped).count(),
                4
            );
            false
        }
        2 | 104 => {
            if i == 104 {
                assert_eq!(power(&g, find(&g, BE)), 3)
            }
            r.next(&mut g);
            assert_eq!(
                count(
                    &g,
                    &g.player(A).hand,
                    if i == 2 { "Wandering Ones" } else { CW }
                ),
                1
            );
            false
        }
        3 => {
            assert_eq!(count(&g, &g.player(B).exile, BA), 1);
            kill(&mut g, &mut r, id);
            find(&g, BA);
            true
        }
        5 => {
            turns(&mut g, &mut r);
            assert_eq!(count(&g, &g.player(A).exile, "Fervor"), 1);
            assert_eq!(power(&g, token(&g, "Zombie")), 2);
            false
        }
        6 => {
            let b = find(&g, BA);
            assert_eq!(power(&g, b), 2);
            turns(&mut g, &mut r);
            assert_eq!(power(&g, b), 4);
            true
        }
        7 => {
            assert_eq!(count(&g, &g.player(B).exile, BA), 1);
            true
        }
        8 => {
            let e = find(&g, "Fervor");
            assert_eq!(g.obj(e).controller, B);
            kill(&mut g, &mut r, id);
            assert_eq!(g.obj(e).controller, A);
            false
        }
        9 | 15 | 66 | 103 => {
            match i {
                9 => assert_eq!(count(&g, &g.player(B).graveyard, "Swamp"), 1),
                15 => assert_eq!(count(&g, &g.player(B).graveyard, BA), 1),
                66 => assert_eq!(g.obj(find(&g, CW)).controller, A),
                _ => {
                    assert_eq!((hand(&g), lib(&g)), (1, 21))
                }
            }
            r.next(&mut g);
            assert_eq!(card(&g), 1);
            false
        }
        10 => {
            assert_eq!(count(&g, &g.player(A).graveyard, "Gigantosaurus"), 2);
            assert!(g.battlefield.contains(&id));
            false
        }
        11 => {
            assert_eq!(own(&g), 44);
            false
        }
        12 => {
            assert_eq!((own(&g), ctr(&g)), (42, 3));
            for j in (0..3).rev() {
                r.next(&mut g);
                if j > 0 {
                    assert_eq!(ctr(&g), j)
                }
            }
            assert_eq!((card(&g), own(&g)), (1, 44));
            false
        }
        13 => {
            r.next(&mut g);
            assert_eq!(own(&g), 39);
            assert!(kw(&g, token(&g, "Faerie"), Keyword::Flying));
            false
        }
        14 => {
            assert_eq!(count(&g, &g.player(A).hand, "Wind Drake"), 1);
            assert_eq!(own(&g), 40);
            false
        }
        16 => {
            assert_eq!(hand(&g), 2);
            for c in ["Suntail Hawk", "Bone Saw"] {
                assert_eq!(count(&g, &g.player(A).hand, c), 1)
            }
            false
        }
        18 => {
            assert_eq!(hand(&g), 0);
            turns(&mut g, &mut r);
            assert_eq!(hand(&g), 1);
            false
        }
        19 => {
            assert_eq!(count(&g, &g.player(A).exile, CW), 1);
            true
        }
        20 => {
            assert_eq!(tok(&g, "Treasure"), 1);
            false
        }
        21 => {
            assert_eq!(count(&g, &g.player(A).hand, "Bone Saw"), 1);
            assert_eq!(g.player(A).graveyard.len(), 1);
            assert_eq!(own(&g), 43);
            false
        }
        22 | 42 | 64 | 95 | 97 => {
            r.next(&mut g);
            if i == 42 {
                assert_eq!(own(&g), 32)
            } else {
                assert_eq!(card(&g), 1)
            }
            i == 22
        }
        23 => {
            assert_eq!((own(&g), life(&g)), (38, 38));
            assert_eq!(count(&g, &g.player(A).graveyard, CW), 1);
            true
        }
        25 => {
            kill(&mut g, &mut r, id);
            let t = token(&g, "Cleric");
            assert_eq!(power(&g, t), 1);
            r.next(&mut g);
            r.use_card(&mut g, t, None);
            assert_ne!(find(&g, n), id);
            false
        }
        26 => {
            let e = find(&g, "Swamp");
            r.target = obj(e);
            kill(&mut g, &mut r, id);
            assert_eq!(count(&g, &g.player(B).graveyard, "Swamp"), 1);
            false
        }
        27 => {
            assert_eq!(count(&g, &g.player(A).hand, CW), 1);
            r.next(&mut g);
            let len = g.player(B).hand.len();
            r.hit(&mut g, id);
            assert_eq!(g.player(B).hand.len() + 1, len);
            false
        }
        28 => {
            turns(&mut g, &mut r);
            assert!(kw(&g, token(&g, "Dragon"), Keyword::Flying));
            r.next(&mut g);
            assert!(tok(&g, "Dragon") > 0);
            false
        }
        31 => {
            let t = find(&g, CW);
            assert_eq!(power(&g, t), 2);
            assert!(kw(&g, t, Keyword::FirstStrike));
            turns(&mut g, &mut r);
            assert_eq!(power(&g, t), 1);
            assert!(!kw(&g, t, Keyword::FirstStrike));
            true
        }
        33 | 69 | 74 => {
            assert_eq!(hand(&g), 1);
            assert!(g.battlefield.contains(&id));
            false
        }
        34 => {
            r.next(&mut g);
            assert_eq!(card(&g), 1);
            false
        }
        35 => {
            find(&g, "Memnite");
            kill(&mut g, &mut r, id);
            assert_eq!(g.obj(g.player(A).library[lib(&g) - 3]).card.name, n);
            false
        }
        36 | 92 | 130 | 136 | 152 => {
            r.next(&mut g);
            if i == 152 {
                assert_eq!(count(&g, &g.player(A).hand, "Island"), 2);
                assert!(g.battlefield.contains(&id))
            } else {
                assert_eq!(count(&g, &g.player(A).hand, n), 1)
            }
            if i == 136 {
                assert_eq!(tok(&g, "Thopter"), 5)
            }
            false
        }
        39 => {
            r.next(&mut g);
            assert_eq!(count(&g, &g.player(A).hand, "Cloud Sprite"), 1);
            false
        }
        40 => {
            assert_eq!(count(&g, &g.player(B).graveyard, "Swamp"), 1);
            true
        }
        41 => {
            assert_eq!(plus(&g, id), 1);
            assert_eq!((own(&g), life(&g)), (41, 39));
            r.next(&mut g);
            r.attack(&mut g, A, id);
            assert_eq!((own(&g), life(&g)), (42, 38));
            false
        }
        44 => {
            assert_eq!(count(&g, &g.player(B).graveyard, "Ornithopter"), 1);
            false
        }
        45 => {
            assert_eq!(count(&g, &g.player(A).graveyard, "Gigantosaurus"), 1);
            assert_eq!(hand(&g), 1);
            false
        }
        46 => {
            for t in [BA, "Gigantosaurus"] {
                assert!(!g.can_block(find(&g, t), id))
            }
            true
        }
        48 | 89 => {
            assert_eq!(g.obj(find(&g, BA)).damage, 1);
            assert_eq!(life(&g), if i == 48 { 39 } else { 40 });
            i == 89
        }
        50 => {
            assert_eq!(count(&g, &g.player(A).hand, "Raging Goblin"), 2);
            assert_eq!(lib(&g), 20);
            false
        }
        52 => {
            assert_eq!(count(&g, &g.player(A).graveyard, BE), 1);
            assert_eq!(count(&g, &g.player(B).graveyard, BE), 1);
            false
        }
        53 | 148 => {
            assert_eq!((lib(&g), g.player(A).graveyard.len()), (21, 1));
            false
        }
        54 => {
            assert_eq!(count(&g, &g.player(B).graveyard, "Murder"), 1);
            true
        }
        56 | 58 => {
            turns(&mut g, &mut r);
            assert_eq!(card(&g), 1);
            true
        }
        57 => {
            kill(&mut g, &mut r, id);
            let t = find(&g, n);
            assert_eq!(plus(&g, t), 1);
            assert!(kw(&g, t, Keyword::Haste));
            false
        }
        59 => {
            kill(&mut g, &mut r, id);
            token(&g, "Equipment");
            false
        }
        65 | 137 => true,
        67 => {
            assert_eq!(hand(&g), 2);
            false
        }
        68 => {
            r.next(&mut g);
            assert_eq!(own(&g), 36);
            false
        }
        72 | 73 | 75 | 76 => {
            let mut negative = g.clone();
            negative.seat.commanders.clear();
            let mut no_lieutenant = Run::new(i);
            no_lieutenant.phase(&mut negative, A, Step::Main2);
            assert_eq!(
                (
                    life(&negative),
                    plus(&negative, id),
                    hand(&negative),
                    tok(&negative, "Thopter")
                ),
                (40, 0, 0, 0)
            );
            r.phase(&mut g, A, Step::Main2);
            match i {
                72 => assert!(kw(&g, token(&g, "Thopter"), Keyword::Haste)),
                73 => assert_eq!(hand(&g), 1),
                75 => {
                    assert_eq!(plus(&g, id), 1);
                    assert_eq!(plus(&g, find(&g, "Tuktuk the Explorer")), 1)
                }
                _ => assert_eq!(life(&g), 37),
            }
            false
        }
        77 => {
            let b = find(&g, BA);
            assert!(!g.can_block(b, id));
            false
        }
        79 => {
            assert_eq!(count(&g, &g.player(A).hand, "Island"), 2);
            false
        }
        81 => {
            assert_eq!(
                g.battlefield.iter().filter(|&&c| g.obj(c).tapped).count(),
                4
            );
            assert_eq!(hand(&g), 1);
            false
        }
        83 => {
            assert_eq!(hand(&g), 2);
            true
        }
        88 => {
            assert_eq!(count(&g, &g.player(B).exile, "Murder"), 1);
            false
        }
        90 => {
            assert_eq!(g.player(B).hand.len(), 2);
            assert_eq!(g.player(B).graveyard.len(), 1);
            assert_eq!(g.player(B).library.len(), 21);
            false
        }
        93 | 139 => {
            assert_eq!(
                (hand(&g), lib(&g), card(&g)),
                if i == 93 { (1, 20, 0) } else { (0, 21, 0) }
            );
            r.next(&mut g);
            let len = g.player(A).graveyard.len();
            r.hit(&mut g, id);
            assert_eq!(g.player(A).graveyard.len(), len + 1);
            i == 93
        }
        94 => {
            assert_eq!(count(&g, &g.player(B).graveyard, BA), 1);
            assert!(g.obj(token(&g, "Zombie")).tapped);
            false
        }
        96 => {
            assert_eq!(count(&g, &g.player(B).exile, BA), 1);
            assert_eq!(plus(&g, id), 1);
            false
        }
        98 => {
            assert_eq!(count(&g, &g.player(A).graveyard, "Think Twice"), 1);
            false
        }
        99 => {
            assert_eq!(plus(&g, find(&g, BE)), 1);
            false
        }
        101 => {
            let h = find(&g, "Raging Goblin");
            assert_eq!(g.obj(h).controller, A);
            assert!(kw(&g, h, Keyword::Haste));
            turns(&mut g, &mut r);
            assert_eq!(count(&g, &g.player(B).exile, "Raging Goblin"), 1);
            kill(&mut g, &mut r, id);
            assert_eq!(g.obj(find(&g, n)).counters.values().sum::<i32>(), 1);
            false
        }
        102 => {
            assert_eq!(count(&g, &g.player(A).hand, BE), 1);
            assert!(g.battlefield.contains(&id));
            false
        }
        106 => {
            kill(&mut g, &mut r, id);
            token(&g, "Elemental");
            r.next(&mut g);
            assert_ne!(find(&g, n), id);
            assert!(kw(&g, find(&g, n), Keyword::Haste));
            false
        }
        109 | 153 => {
            let t = find(&g, BE);
            assert!(g.obj(t).moved_from.is_some());
            false
        }
        110 | 112 => {
            assert_eq!(count(&g, &g.player(B).hand, BA), 1);
            i == 110
        }
        111 => {
            let b = find(&g, BE);
            assert_eq!(plus(&g, b), 2);
            kill(&mut g, &mut r, id);
            assert_eq!(plus(&g, b), 4);
            false
        }
        113 => {
            assert_eq!(hand(&g), 1);
            true
        }
        114 => {
            assert_eq!(hand(&g), 2);
            false
        }
        115 => {
            kill(&mut g, &mut r, id);
            assert_eq!(power(&g, token(&g, "Elemental")), 1);
            false
        }
        116 => {
            turns(&mut g, &mut r);
            r.phase(&mut g, B, Step::Main2);
            assert!(g.obj(find(&g, BA)).tapped);
            false
        }
        119 => {
            assert_eq!(plus(&g, id), 0);
            turns(&mut g, &mut r);
            assert_eq!(hand(&g), 1);
            true
        }
        122 | 127 => {
            let b = find(&g, BE);
            let k = if i == 122 {
                Keyword::Deathtouch
            } else {
                Keyword::Trample
            };
            assert!(kw(&g, b, k.clone()));
            r.next(&mut g);
            assert!(!kw(&g, b, k.clone()));
            r.attack(&mut g, A, id);
            assert!(kw(&g, b, k));
            if i == 127 {
                assert_eq!(plus(&g, b), 2)
            }
            false
        }
        123 => {
            find(&g, BE);
            find(&g, CW);
            assert!(g.player(A).graveyard.is_empty());
            false
        }
        135 => {
            assert!(kw(&g, id, Keyword::Hexproof));
            r.next(&mut g);
            r.attack(&mut g, A, id);
            assert!(g.obj(find(&g, BA)).tapped);
            false
        }
        138 => {
            assert_eq!(power(&g, token(&g, "Rhino")), 4);
            assert_eq!(ctr(&g), 1);
            false
        }
        141 => {
            kill(&mut g, &mut r, id);
            assert_eq!(power(&g, token(&g, "Golem")), 5);
            false
        }
        142 => {
            assert_eq!(life(&g), 38);
            false
        }
        150 => {
            assert_eq!(plus(&g, id), 2);
            assert_eq!(life(&g), 36);
            false
        }
        155 => {
            assert_eq!(own(&g), 43);
            kill(&mut g, &mut r, id);
            assert_eq!(power(&g, token(&g, "Rhino")), 4);
            true
        }
        156 => {
            assert_eq!(g.player(A).exile.len(), 7);
            kill(&mut g, &mut r, id);
            assert!(g.player(A).exile.is_empty());
            find(&g, CW);
            false
        }
        _ => true,
    };
    if !extra {
        return;
    }
    let mut field = vec![
        "Island", "Island", "Island", "Swamp", "Swamp", "Swamp", "Forest", "Forest", "Forest",
        "Mountain", "Mountain", "Mountain", "Plains", "Plains", "Plains",
    ];
    let mut h = Vec::new();
    let mut grave = Vec::new();
    let mut op = vec![
        "Swamp", "Swamp", "Island", "Swamp", "Swamp", "Forest", "Mountain",
    ];
    let mut oh = vec!["Murder", "Murder", "Shock", "Giant Growth"];
    let mut lib_cards = vec!["Plains"; 22];
    let mut who = 0;
    let mut in_hand = false;
    match i {
        1 => {
            h.extend(["Memnite", "Memnite"]);
            op.push(BA)
        }
        3 | 6 | 32 | 38 | 56 | 58 => {
            grave.push(n);
            if i == 6 || i == 32 {
                op.push(BE)
            }
            if i == 38 {
                field.push(BE)
            }
        }
        4 | 121 | 132 => h.extend(["Giant Growth", "Giant Growth"]),
        7 | 110 | 113 => {
            in_hand = true;
            op.push(BA)
        }
        17 => {
            field.push(BE);
            op.extend([BA, CW])
        }
        19 => {
            h.push(BA);
            grave.push(BE)
        }
        22 | 49 => op.extend([BE, "Wind Drake", "Ornithopter"]),
        23 | 40 | 46 | 54 | 83 | 85 | 87 | 89 | 93 | 105 | 119 | 155 => {
            in_hand = true;
            op.push(BA);
            if i == 54 {
                h.push("Street Wraith")
            }
            if i == 105 {
                h.push("Memnite")
            }
            if i == 46 {
                field.push(BE)
            }
            if i == 87 {
                op.push(BE)
            }
        }
        24 | 31 => h.push(n),
        29 => op.push(BA),
        30 => h.extend(["Battlegrowth", "Battlegrowth"]),
        37 | 60 | 80 | 128 | 144 | 146 => {
            h.extend(["Revitalize", "Revitalize"]);
            grave.push(BE)
        }
        43 | 47 | 63 | 71 | 78 | 84 | 100 | 108 | 125 | 133 | 145 => {
            field.extend([BE, "Suntail Hawk"])
        }
        51 | 55 | 120 | 131 | 147 | 151 => {
            who = 1;
            op.push(BE);
            if i == 55 {
                op.push("Memnite")
            }
        }
        61 => {}
        62 => {
            field.push(BE);
            h.push("Divination")
        }
        // Partner targets use same-name fixtures. They are never added to the shipping card list.
        65 | 137 => {
            in_hand = true;
            op.push(BE);
            lib_cards[1] = if i == 65 {
                "Laurine, the Diversion"
            } else {
                "Rhoda, Geist Avenger"
            };
            h.push("Murder")
        }
        70 | 82 => grave.extend([BA]),
        86 => {}
        91 | 117 => {
            h.push("Street Wraith");
            op.push(BA)
        }
        107 => {
            h.push("Raise Dead");
            grave.push(BE)
        }
        118 => oh.push("Plains"),
        124 => {
            in_hand = true;
            who = 1;
            op.push(BE)
        }
        126 | 149 => h.push("Memnite"),
        129 => {}
        154 => h.push("Divination"),
        134 => field.push(BE),
        140 => {
            h.push("Plains");
            grave.push(BE)
        }
        143 => field.push(BE),
        _ => panic!("unhandled case {i} {n}"),
    }
    if in_hand {
        h.insert(0, n)
    } else if !grave.contains(&n) && !h.contains(&n) {
        field.push(n)
    }
    let fx = json!({"name":"play","players":[{"life":40,"hand":h,"battlefield":field,"graveyard":grave,"library":lib_cards},{"life":40,"hand":oh,"battlefield":op,"library":vec!["Island";22]}],"start":{"active":who,"phase":"main1","turn":5}});
    let mut db = practice::catalog_db(&[
        "Name:Laurine, the Diversion\nManaCost:3 R\nTypes:Legendary Creature Human Rogue\nPT:3/3",
        "Name:Rhoda, Geist Avenger\nManaCost:2 W\nTypes:Legendary Creature Human Soldier\nPT:3/3",
    ]);
    let mut g = mtg_engine::scenario::build(&mut db, &serde_json::from_value(fx).unwrap()).unwrap();
    let id = *g
        .battlefield
        .iter()
        .chain(&g.player(A).hand)
        .chain(&g.player(A).graveyard)
        .find(|&&x| g.obj(x).card.name == n)
        .unwrap();
    let mut r = Run::new(i);
    let ability = |g: &mut Game, r: &mut Run, c| r.use_card(g, c, None);
    let cast = |g: &mut Game, r: &mut Run, c| r.cast(g, A, c, None);
    let target = |g: &mut Game, r: &mut Run, c, x| r.cast(g, A, c, obj(x));
    let dead = |g: &mut Game, r: &mut Run| {
        let b = find(g, BE);
        kill(g, r, b)
    };
    let activate = |g: &mut Game, r: &mut Run| ability(g, r, id);
    let alt = |g: &mut Game, r: &mut Run| {
        let oo = g.legal_actions_of_card(A, id);
        let a = oo
            .iter()
            .find(|a| matches!(a,Action::Cast{choices,..} if choices.alt.is_some()||choices.kicked))
            .unwrap_or_else(|| panic!("expected alternate cast {n}: {oo:?}"));
        submit(g, a.clone());
        r.settle(g)
    };
    let energy = |g: &Game| g.player_counter(A, &CounterKind::Named("ENERGY".to_owned()));
    let draw = |g: &mut Game, r: &mut Run| cast(g, r, "Revitalize");
    match i {
        1 => {
            let b = find(&g, BA);
            r.target = obj(b);
            cast(&mut g, &mut r, "Memnite");
            cast(&mut g, &mut r, "Memnite");
            assert_eq!(energy(&g), 2);
            r.next(&mut g);
            r.attack(&mut g, A, id);
            assert_eq!(energy(&g), 0);
            assert_eq!(plus(&g, id), 1);
            assert!(g.obj(b).tapped)
        }
        3 | 6 | 32 | 38 | 56 | 58 => {
            activate(&mut g, &mut r);
            let t = find(&g, n);
            if matches!(i, 3 | 32) {
                assert!(g.obj(t).token);
                assert_eq!(count(&g, &g.player(A).exile, n), 1)
            }
            if i != 3 {
                assert!(kw(&g, t, Keyword::Haste))
            }
            if i == 6 {
                assert_eq!(count(&g, &g.player(B).graveyard, BE), 1)
            }
            if i == 38 {
                r.target = opp;
                dead(&mut g, &mut r);
                assert_eq!(g.player(B).library.len(), 20)
            }
            turns(&mut g, &mut r);
            if i == 32 {
                assert!(!g.battlefield.contains(&t));
                assert_eq!(count(&g, &g.player(B).graveyard, BE), 1)
            }
            if matches!(i, 6 | 38 | 56 | 58) {
                assert_eq!(count(&g, &g.player(A).exile, n), 1);
                assert_eq!(card(&g), 0)
            }
        }
        4 | 121 | 132 => {
            let t = g.card_view(id).toughness.unwrap();
            target(&mut g, &mut r, "Giant Growth", id);
            if i == 121 {
                assert_eq!(g.card_view(id).toughness.unwrap(), t);
                target(&mut g, &mut r, "Giant Growth", id)
            }
            assert_eq!(
                g.card_view(id).toughness.unwrap(),
                t + if i == 4 { 6 } else { 3 }
            );
            if i == 132 {
                assert_eq!(lib(&g), 21)
            }
            turns(&mut g, &mut r);
            assert_eq!(g.card_view(id).toughness.unwrap(), t)
        }
        7 | 110 | 113 => {
            let b = find(&g, BA);
            std::sync::Arc::make_mut(&mut g.objects[b.0 as usize]).tapped = true;
            activate(&mut g, &mut r);
            assert_eq!(count(&g, &g.player(A).exile, n), 1);
            for _ in 0..if i == 7 {
                5
            } else if i == 110 {
                3
            } else {
                1
            } {
                r.next(&mut g)
            }
            if i == 113 {
                let c = g.player(A).exile[0];
                submit(
                    &mut g,
                    Action::Cast {
                        card: c,
                        choices: mtg_engine::Choices {
                            alt: Some(mtg_engine::decision::AltCast::Foretold),
                            ..Default::default()
                        },
                    },
                );
                r.settle(&mut g)
            }
            let t = find(&g, n);
            if i != 113 {
                assert!(kw(&g, t, Keyword::Haste))
            }
        }
        17 => {
            dead(&mut g, &mut r);
            assert_eq!(g.player(B).graveyard.len(), 2);
            kill(&mut g, &mut r, id);
            assert_eq!(g.player(B).graveyard.len(), 4)
        }
        19 => {
            let b = g.player(A).graveyard[0];
            r.target = obj(b);
            r.hit(&mut g, id);
            assert_eq!(count(&g, &g.player(A).exile, BE), 1);
            cast(&mut g, &mut r, BA);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&x| g.obj(x).tapped && x != id)
                    .count(),
                3
            )
        }
        22 | 49 | 51 | 55 | 120 | 131 | 147 | 151 => {
            let b = find(&g, BE);
            let player = if who == 0 { A } else { B };
            let other = if who == 0 { B } else { A };
            let atk = if player == A { id } else { b };
            let a = vec![(atk, Target::Player(other))];
            let mut blocks = if player == A {
                vec![(b, id)]
            } else {
                vec![(id, b)]
            };
            let mut attacks = a;
            if i == 55 {
                let m = find(&g, "Memnite");
                attacks.push((m, Target::Player(A)));
                blocks.push((id, m))
            }
            if i == 22 {
                blocks.push((find(&g, "Wind Drake"), id));
                blocks[0] = (find(&g, "Ornithopter"), id)
            }
            r.until(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            submit(&mut g, Action::DeclareAttackers { attackers: attacks });
            r.until(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            submit(&mut g, Action::DeclareBlockers { blocks });
            r.settle(&mut g);
            match i {
                22 => assert_eq!(power(&g, id), 9),
                49 => assert_eq!(g.obj(b).damage, 1),
                51 => assert_eq!(own(&g), 44),
                55 => assert_eq!(power(&g, id), 5),
                120 => assert_eq!(g.card_view(id).toughness, Some(5)),
                131 => {
                    r.phase(&mut g, B, Step::Main2);
                    assert_eq!(card(&g), 1)
                }
                147 => {
                    r.phase(&mut g, A, Step::Main1);
                    r.phase(&mut g, B, Step::Main1);
                    assert!(g.obj(b).tapped)
                }
                151 => {
                    r.phase(&mut g, B, Step::Main2);
                    assert_eq!(count(&g, &g.player(B).hand, BE), 1)
                }
                _ => unreachable!(),
            }
            if i == 22 || i == 55 {
                r.phase(&mut g, other, Step::Main1);
                assert_eq!(power(&g, id), if i == 22 { 7 } else { 3 })
            }
        }
        23 | 40 | 46 | 54 | 83 | 85 | 87 | 89 | 93 | 105 | 119 | 155 => {
            let b = find(&g, BA);
            r.target = obj(b);
            if i == 105 {
                cast(&mut g, &mut r, "Memnite")
            }
            if i == 40 {
                r.target = obj(*g
                    .battlefield
                    .iter()
                    .find(|&&x| g.obj(x).controller == B && g.obj(x).card.name == "Swamp")
                    .unwrap())
            }
            alt(&mut g, &mut r);
            if matches!(i, 23 | 40 | 46 | 54 | 83 | 85 | 87) {
                assert_eq!(card(&g), 1)
            }
            match i {
                23 => assert_eq!(life(&g), 38),
                40 => assert_eq!(count(&g, &g.player(B).graveyard, "Swamp"), 1),
                46 => {
                    let ally = find(&g, BE);
                    assert!(!g.can_block(b, ally));
                    turns(&mut g, &mut r);
                    assert!(g.can_block(b, ally))
                }
                54 => assert_eq!(g.player(B).graveyard.len(), 1),
                83 => assert_eq!(lib(&g), 20),
                85 => assert_eq!(g.obj(*g.player(B).library.last().unwrap()).card.name, BA),
                87 => assert_eq!(power(&g, b), 1),
                89 => {
                    turns(&mut g, &mut r);
                    assert_eq!(count(&g, &g.player(A).exile, n), 1)
                }
                93 => {
                    let t = find(&g, n);
                    assert!(!g.is_creature(t));
                    for _ in 0..4 {
                        r.next(&mut g)
                    }
                    assert!(g.is_creature(t))
                }
                105 => {
                    let m = find(&g, "Memnite");
                    assert!(kw(&g, m, Keyword::Haste));
                    assert_eq!(power(&g, m), 2)
                }
                119 => {
                    let t = find(&g, n);
                    assert_eq!(plus(&g, t), 1);
                    turns(&mut g, &mut r);
                    assert!(g.battlefield.contains(&t))
                }
                155 => {
                    assert!(kw(&g, find(&g, n), Keyword::Haste));
                    turns(&mut g, &mut r);
                    assert_eq!(card(&g), 1);
                    assert_eq!(hand(&g), 1)
                }
                _ => unreachable!(),
            }
        }
        24 | 31 => {
            activate(&mut g, &mut r);
            assert_eq!(card(&g), 1);
            assert_eq!(hand(&g), 1)
        }
        29 => {
            let b = find(&g, BA);
            r.target = obj(b);
            r.phase(&mut g, A, Step::Main2);
            assert!(g.obj(b).tapped)
        }
        30 => {
            for _ in 0..2 {
                target(&mut g, &mut r, "Battlegrowth", id)
            }
            assert_eq!(plus(&g, id), 2);
            assert_eq!(lib(&g), 21)
        }
        37 | 60 | 80 | 128 | 144 | 146 => {
            r.target = obj(id);
            draw(&mut g, &mut r);
            match i {
                37 => {
                    draw(&mut g, &mut r);
                    assert_eq!(plus(&g, id), 2);
                    assert_eq!(lib(&g), 19)
                }
                60 => {
                    turns(&mut g, &mut r);
                    assert_eq!(life(&g), 37)
                }
                80 => assert_eq!(plus(&g, id), 1),
                128 => {
                    assert_eq!(plus(&g, id), 1);
                    assert!(kw(&g, id, Keyword::Indestructible));
                    turns(&mut g, &mut r);
                    assert!(!kw(&g, id, Keyword::Indestructible))
                }
                144 => {
                    draw(&mut g, &mut r);
                    assert_eq!(r.arr, vec![1])
                }
                146 => assert_eq!(count(&g, &g.player(A).hand, BE), 1),
                _ => unreachable!(),
            }
        }
        43 | 47 | 63 | 71 | 78 | 84 | 100 | 108 | 125 | 133 | 145 => {
            let hawk = find(&g, "Suntail Hawk");
            dead(&mut g, &mut r);
            if i == 71 {
                kill(&mut g, &mut r, id)
            }
            match i {
                43 => {
                    r.cast(&mut g, B, "Shock", obj(hawk));
                    assert_eq!(lib(&g), 21)
                }
                47 => {
                    turns(&mut g, &mut r);
                    assert_eq!(count(&g, &g.player(A).hand, BE), 1)
                }
                63 | 133 => assert_eq!(plus(&g, id), 1),
                71 => assert_eq!(plus(&g, hawk), 1),
                78 => {
                    token(&g, "Clue");
                    r.attack(&mut g, A, hawk);
                    assert_eq!(power(&g, hawk), 2)
                }
                84 => assert_eq!(r.arr, vec![1]),
                100 => assert!(card(&g) == 1 || plus(&g, id) == 1),
                108 => assert!(kw(&g, token(&g, "Spirit"), Keyword::Flying)),
                125 => {
                    turns(&mut g, &mut r);
                    assert_eq!(plus(&g, id), 1)
                }
                145 => assert_eq!((own(&g), life(&g)), (42, 38)),
                _ => unreachable!(),
            }
        }
        61 => {
            r.hit(&mut g, id);
            turns(&mut g, &mut r);
            assert_eq!(count(&g, &g.player(A).library, n), 1)
        }
        62 => {
            let b = find(&g, BE);
            r.target = obj(b);
            cast(&mut g, &mut r, "Divination");
            assert_eq!(plus(&g, b), 2);
            r.until(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            submit(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(id, Target::Player(B)), (b, Target::Player(B))],
                },
            );
            r.settle(&mut g);
            assert!(kw(&g, b, Keyword::Flying))
        }
        65 | 137 => {
            r.target = Some(Target::Player(A));
            cast(&mut g, &mut r, n);
            assert_eq!(count(&g, &g.player(A).hand, lib_cards[1]), 1);
            let b = find(&g, BE);
            if i == 65 {
                target(&mut g, &mut r, "Murder", b);
                token(&g, "Blood");
                assert_eq!(own(&g), 41)
            } else {
                r.target = obj(b);
                r.phase(&mut g, A, Step::Main2);
                assert!(g.obj(b).tapped)
            }
        }
        70 | 82 => {
            kill(&mut g, &mut r, id);
            if i == 70 {
                assert!(g.obj(find(&g, n)).tapped)
            } else {
                find(&g, BA);
                assert_eq!(count(&g, &g.player(A).exile, n), 1)
            }
        }
        86 => {
            r.hit(&mut g, id);
            assert_eq!(g.player(B).hand.len(), 0)
        }
        91 | 117 => {
            let b = find(&g, BA);
            let p = power(&g, id);
            let c = g.player(A).hand[0];
            ability(&mut g, &mut r, c);
            if i == 91 {
                assert_eq!(power(&g, b), 2)
            } else {
                assert_eq!(power(&g, id), p + 1)
            }
            turns(&mut g, &mut r);
            assert_eq!(power(&g, id), p);
            assert_eq!(power(&g, b), 4)
        }
        107 => {
            let t = g.player(A).graveyard[0];
            target(&mut g, &mut r, "Raise Dead", t);
            turns(&mut g, &mut r);
            token(&g, "Treasure");
        }
        118 | 140 => {
            let p = if i == 118 { B } else { A };
            if p == B {
                turns(&mut g, &mut r)
            }
            let c = *g
                .player(p)
                .hand
                .iter()
                .find(|&&x| g.obj(x).card.name == "Plains")
                .unwrap();
            submit(
                &mut g,
                Action::PlayLand {
                    card: c,
                    back: false,
                },
            );
            r.settle(&mut g);
            if i == 118 {
                assert_eq!(own(&g), 43)
            } else {
                assert_eq!(count(&g, &g.player(A).exile, BE), 1);
                kill(&mut g, &mut r, id);
                find(&g, BE);
            }
        }
        124 => {
            let b = find(&g, BE);
            r.attack(&mut g, B, b);
            cast(&mut g, &mut r, n);
            assert_eq!(count(&g, &g.player(B).exile, BE), 1);
            let t = find(&g, n);
            kill(&mut g, &mut r, t);
            assert_eq!(count(&g, &g.battlefield, BE), 1)
        }
        126 | 149 => {
            cast(&mut g, &mut r, "Memnite");
            if i == 126 {
                assert_eq!(hand(&g), 1)
            } else {
                assert_eq!(own(&g), 41)
            }
        }
        129 => {
            r.cast(&mut g, B, "Shock", obj(id));
            assert_eq!(own(&g), 41);
            token(&g, "Saproling");
        }
        134 => {
            let b = find(&g, BE);
            kill(&mut g, &mut r, b);
            assert_eq!(hand(&g), 1)
        }
        143 => {
            dead(&mut g, &mut r);
            r.cast(&mut g, B, "Shock", obj(id));
            r.cast(&mut g, B, "Murder", obj(id));
            assert_eq!(count(&g, &g.player(A).hand, BE), 1)
        }
        154 => {
            cast(&mut g, &mut r, "Divination");
            assert_eq!(power(&g, token(&g, "Officer")), 2)
        }
        _ => unreachable!(),
    }
}
