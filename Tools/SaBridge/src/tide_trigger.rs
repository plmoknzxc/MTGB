//! Trigger cases: a legal AI cast followed by combat, spell or ability events.
//! The human cast starts separately from the identical pre-event state.
use super::*;
use mtg_engine::{
    card::{CounterKind, Keyword},
    scenario, Step,
};
const BE: &str = "Runeclaw Bear";
const CW: &str = "Storm Crow";
const OP: &str = "Walking Corpse";
// The trigger lane occupies the contiguous, frozen sequence 6373 through 6499.
fn index(row: &Value) -> u64 {
    row["seq"].as_u64().unwrap() - 6373
}
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&c| g.obj(c).card.name == n)
        .unwrap_or_else(|| panic!("missing {n}"))
}
fn count(g: &Game, z: &[ObjectId], n: &str) -> usize {
    z.iter().filter(|&&c| g.obj(c).card.name == n).count()
}
fn stat(g: &Game, id: ObjectId) -> (i32, i32) {
    assert!(g.battlefield.contains(&id));
    let v = g.card_view(id);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn plus(g: &Game, id: ObjectId) -> i32 {
    *g.obj(id).counters.get(&CounterKind::P1P1).unwrap_or(&0)
}
fn kw(g: &Game, id: ObjectId, k: Keyword) -> bool {
    g.card_view(id).keywords.contains(&k)
}
fn tok(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&c| {
            g.obj(c).token
                && g.obj(c).controller == A
                && (g.characteristics(c).types.has_subtype(n) || g.obj(c).card.name == n)
        })
        .unwrap_or_else(|| panic!("missing {n} token"))
}
fn ready(g: &Game) -> bool {
    matches!(g.pending(), Decision::Priority { .. })
        && g.stack.is_empty()
        && g.cast_window().is_none()
}
fn submit(g: &mut Game, a: Action) {
    let p = g.pending().player().unwrap();
    g.submit(p, a.clone())
        .unwrap_or_else(|e| panic!("bad {a:?}: {e:?}"));
}
struct Run {
    i: u64,
    target: Option<Target>,

    accept: bool,
    mode: usize,
}
impl Run {
    fn new(i: u64) -> Self {
        Self {
            i,
            target: None,

            accept: true,
            mode: 0,
        }
    }
    fn step(&mut self, g: &mut Game) {
        let p = g.pending().player().unwrap();
        let a = match g.pending() {
            Decision::Arrange { cards, .. } if matches!(self.i, 31 | 108) => Action::Arrange {
                piles: vec![vec![], cards],
            },
            Decision::Priority { .. } if g.cast_window().is_some() => g
                .legal_actions(p)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .expect("declined free cast"),
            Decision::Priority { .. } => Action::Pass,
            Decision::DeclareAttackers { .. } | Decision::DeclareBlockers { .. } => {
                scenario::default_answer(g).unwrap().1
            }
            Decision::PickTargets { options, .. }
                if self.target.is_some_and(|v| options.contains(&v)) =>
            {
                Action::PickTargets {
                    targets: vec![self.target.unwrap()],
                }
            }
            Decision::PickCards {
                mut options, max, ..
            } if p == A => {
                let wanted = match self.i {
                    16 | 122 => "Forest",
                    61 | 91 => ME,
                    36 | 18 | 95 => CW,
                    90 => BA,
                    47 => BS,
                    11 => "Wind Drake",
                    1 | 53 => ME,
                    _ => "Plains",
                };
                options.sort_by_key(|&x| g.obj(x).card.name != wanted);
                options.truncate(max);
                Action::PickCards { cards: options }
            }
            Decision::PickTargets { options, max, .. } if self.i == 88 => Action::PickTargets {
                targets: options.into_iter().take(max).collect(),
            },
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::TriggerMode,
                ..
            } => Action::PickOptions {
                picks: vec![self.mode],
            },
            Decision::PickOptions {
                purpose:
                    mtg_engine::decision::Purpose::Optional | mtg_engine::decision::Purpose::PayCost,
                ..
            } => Action::yes(self.accept),

            _ => practice::bot(g, p),
        };
        submit(g, a);
    }
    fn until(&mut self, g: &mut Game, done: impl Fn(&Game) -> bool) {
        for _ in 0..150 {
            if done(g) {
                return;
            }
            self.step(g)
        }
        panic!("stuck {:?}", g.pending())
    }
    fn settle(&mut self, g: &mut Game) {
        self.until(g, ready)
    }
    fn phase(&mut self, g: &mut Game, p: PlayerId, step: Step) {
        self.until(g, |g| ready(g) && g.active == p && g.step == step)
    }
    fn next(&mut self, g: &mut Game) {
        self.phase(g, B, Step::Main1);
        self.phase(g, A, Step::Main1)
    }
    fn attack(&mut self, g: &mut Game, p: PlayerId, ids: &[ObjectId], to: Target) {
        self.until(g, |g| {
            g.active == p && matches!(g.pending(), Decision::DeclareAttackers { .. })
        });
        submit(
            g,
            Action::DeclareAttackers {
                attackers: ids.iter().map(|&id| (id, to)).collect(),
            },
        );
        self.settle(g)
    }
    fn cast(&mut self, g: &mut Game, p: PlayerId, name: &str, target: Option<Target>) {
        if g.pending().player() != Some(p) {
            submit(g, Action::Pass)
        }
        let id = *g
            .player(p)
            .hand
            .iter()
            .find(|&&c| g.obj(c).card.name == name)
            .expect(name);
        submit(g, Action::cast(id, target.into_iter().collect()));
        self.settle(g)
    }
    fn mana(&mut self, g: &mut Game, id: ObjectId) {
        submit(
            g,
            Action::ActivateMana {
                source: id,
                index: 0,
                color: None,
            },
        );
        self.settle(g)
    }
}
const BA: &str = "Rumbling Baloth";
const ME: &str = "Memnite";
const BS: &str = "Bone Saw";
const SH: &str = "Shock";
const BG: &str = "Battlegrowth";
const SA: &str = "Sacred Nectar";
const GG: &str = "Giant Growth";
const WI: &str = "Fugitive Wizard";
const IS: &str = "Isamaru, Hound of Konda";
fn tokens(g: &Game, n: &str) -> usize {
    g.battlefield
        .iter()
        .filter(|&&c| {
            g.obj(c).controller == A
                && g.obj(c).token
                && (g.characteristics(c).types.has_subtype(n) || g.obj(c).card.name == n)
        })
        .count()
}
fn life(g: &Game) -> (i32, i32) {
    (g.player(A).life, g.player(B).life)
}
fn hand(g: &Game, p: PlayerId) -> usize {
    g.player(p).hand.len()
}
fn grave(g: &Game, p: PlayerId, n: &str) -> usize {
    count(g, &g.player(p).graveyard, n)
}
fn tapped(g: &Game) -> usize {
    g.battlefield
        .iter()
        .filter(|&&id| g.obj(id).controller == A && g.obj(id).tapped)
        .count()
}
fn land(g: &mut Game, r: &mut Run, p: PlayerId, n: &str) {
    let card = *g
        .player(p)
        .hand
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .unwrap();
    submit(g, Action::PlayLand { card, back: false });
    r.settle(g);
}
pub(super) fn prepare(g: &mut Game, row: &Value) {
    if matches!(index(row), 7 | 22 | 23 | 88) {
        let bear = find(g, BE);
        std::sync::Arc::make_mut(&mut g.objects[bear.0 as usize])
            .counters
            .insert(CounterKind::P1P1, 2);
    }
    if matches!(index(row), 10 | 20 | 97 | 120) {
        let bear = find(g, BE);
        std::sync::Arc::make_mut(&mut g.objects[bear.0 as usize]).tapped = true;
    }
}
pub(super) fn pick(_: &Game, row: &Value, m: &practice::Menu, _: &Selection) -> Option<usize> {
    if matches!(index(row), 21 | 50) && m.kind == "dialog" {
        assert!(m.message.contains("支付{2}"), "{}", m.message);
        assert!(m.choices.iter().any(|c| c.key == "choice:0"));
        return m.choices.iter().position(|c| c.key == "choice:1");
    }
    None
}
pub(super) fn resolved(g: &Game, row: &Value) {
    let src = source(g, row);
    if matches!(index(row), 21 | 50) {
        assert_eq!(tokens(g, &g.obj(src).card.name), 1);
        assert_eq!(tapped(g), 4);
    }
    permanent(g, row)
}
fn permanent(g: &Game, row: &Value) {
    let src = source(g, row);
    assert_eq!(g.obj(src).controller, A);
    match index(row) {
        6 | 7 | 15 => assert_eq!(plus(g, src), 2),
        21 | 33 | 46 | 95 | 111 => assert!(g.obj(src).attached_to.is_some()),
        96 => assert_eq!(stat(g, src), (1, 1)),
        _ => (),
    }
}
pub(super) fn activate(mut g: Game, row: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    super::super::stride_tests::trigger::branch(row, frames, replies);
    if matches!(index(row), 61 | 68 | 84) {
        secondary(&mut g, row, frames, replies)
    }
}
pub(super) fn check(mut g: Game, row: &Value) {
    prepare(&mut g, row);
    let n = row["name"].as_str().unwrap();
    let mut r = Run::new(index(row));
    let card = g.player(A).hand[0];
    let a = practice::bot(&g, A);
    assert!(
        matches!(a,Action::Cast{card:id,..}if id==card),
        "expected cast got {a:?}"
    );
    submit(&mut g, a);
    r.settle(&mut g);
    permanent(&g, row);
    let src = source(&g, row);
    assert_ne!(src, card);
    if !row["support"].as_array().unwrap().is_empty() || matches!(r.i, 39 | 81 | 50 | 21) {
        let mut f = row["fixture"].clone();
        f["players"][0]["hand"]
            .as_array_mut()
            .unwrap()
            .extend(row["support"].as_array().unwrap().clone());
        let mut db = practice::catalog_db(&["Name:Test Journey\nManaCost:1 G\nTypes:Creature Warrior\nPT:2/2\nAlternateMode:Adventure\nALTERNATE\nName:Journey Reward\nManaCost:W\nTypes:Sorcery Adventure\nA:SP$ GainLife | LifeAmount$ 2\n"]);
        if matches!(r.i, 39 | 81) {
            f["players"][0]["hand"]
                .as_array_mut()
                .unwrap()
                .push(json!("Test Journey"))
        }
        g = scenario::build(&mut db, &serde_json::from_value(f).unwrap()).unwrap();
        prepare(&mut g, row);
        if matches!(r.i, 21 | 50) {
            let mut a = Action::cast(
                g.player(A).hand[0],
                if r.i == 21 {
                    vec![Target::Object(find(&g, OP))]
                } else {
                    vec![]
                },
            );
            if let Action::Cast {
                ref mut choices, ..
            } = a
            {
                choices.times = 1
            }
            submit(&mut g, a);
            r.settle(&mut g)
        } else {
            let target = match r.i {
                33 => Some(Target::Object(find(&g, OP))),
                46 | 95 | 111 => Some(Target::Object(find(&g, BE))),
                _ => None,
            };
            r.cast(&mut g, A, n, target);
        }
    }
    let src = source(&g, row);
    effect(&mut g, &mut r, src, n);
}
fn source(g: &Game, row: &Value) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| {
            g.obj(id).card.name == row["name"] && g.obj(id).moved_from.is_some() && !g.obj(id).token
        })
        .expect("cast permanent")
}
fn secondary(g: &mut Game, row: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    use super::super::{card, views, LibraryMemory};
    let n = row["name"].as_str().unwrap();
    let key = row["key"].as_str().unwrap();
    let i = index(row);
    let mut sel = Selection::default();
    let mut ids = practice::Printings::default();
    let mut mem = LibraryMemory::default();
    let mut r = Run::new(i);

    let bear = find(g, BE);
    r.cast(g, A, n, None);
    let src = find(g, n);
    r.next(g);
    ids.set_fixture(src, key);
    if i == 84 {
        let act=g.legal_actions_of_card(A,src).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().any(|&v|v==Target::Object(bear)))).unwrap();
        let selected = super::super::stride_tests::tap::replay(
            g,
            row,
            mtg_engine::Zone::Battlefield,
            act,
            frames,
            replies,
        );
        submit(g, selected);
        r.settle(g);
        assert_eq!(g.obj(src).attached_to, Some(bear));
        return;
    }
    let wanted = vec![bear];
    let mut paid = false;
    for step in 0..6 {
        let m = practice::menu(g, &sel, false).unwrap();
        let pos = m
            .choices
            .iter()
            .position(|c| {
                if step == 0 {
                    return c.key == format!("card:{}", src.0 + 1);
                }
                match &c.answer {
                    Answer::Submit(Action::Activate { source, .. }) => {
                        *source == src && sel.cards == wanted
                    }
                    Answer::Pay(_) => true,
                    Answer::Toggle(id) => wanted.get(sel.cards.len()) == Some(id),
                    _ => false,
                }
            })
            .unwrap_or_else(|| {
                panic!(
                    "{n} {step} {} {:?}",
                    m.message,
                    m.choices
                        .iter()
                        .map(|c| (&c.key, &c.label))
                        .collect::<Vec<_>>()
                )
            });
        let seq = frames.len() + 1;
        let mut view = views(g, &ids, &mem, "Constructed", 1, true, &sel).remove(0);
        let options = m
            .choices
            .iter()
            .map(|c| {
                let mut opt = json!({"id":c.key,"label":c.label});
                match c.answer {
                    Answer::Toggle(id) => {
                        opt["card"] = card(g, &ids, &g.card_view_for(id, A), "Battlefield");
                        opt["selected"] = json!(sel.cards.contains(&id));
                    }
                    Answer::Pay(_) if step > 0 => opt["faceKind"] = json!("activation"),
                    _ => (),
                }
                opt
            })
            .collect::<Vec<_>>();
        let (min, max) = if sel.payment.is_some() {
            m.tap_limit
                .map(|limit| (0, limit))
                .unwrap_or((m.bottom, m.bottom))
        } else {
            (1, 1)
        };
        let mut req = json!({"seat":1,"playerSeat":1,"kind":m.kind,"message":m.message,"requestId":seq,"options":options,"minCount":min,"maxCount":max});
        if step > 0 {
            req["sourceCardId"] = json!(src.0 + 1);
            req["sourceCard"] = card(g, &ids, &g.card_view_for(src, A), "Battlefield");
        }
        let op = if step == 0 {
            "target"
        } else if sel.payment.is_some() {
            "target"
        } else {
            "mode"
        };
        view["request"] = req;
        view["awaitingInput"] = json!(true);
        frames.push(json!({"seq":seq,"name":n,"result":{"view":view,"index":pos,"option":m.choices[pos].key,"key":key,"operation":op}}));
        if let Some(v) = replies.get(seq - 1) {
            assert_eq!(v["name"], n);
            assert_eq!(v["seq"], seq);
            assert_eq!(v["key"], key);
            assert_eq!(v["index"], pos);
            assert_eq!(v["error"], "");
            assert_eq!(v["calls"], 1);
        }
        match m.choices[pos].answer.clone() {
            Answer::HandMenu(hand_menu) => {
                sel = Selection {
                    hand_menu,
                    ..Default::default()
                }
            }
            Answer::Pay(a) => {
                sel = Selection {
                    payment: Some(a),
                    ..Default::default()
                }
            }
            Answer::Toggle(c) => sel.cards.push(c),
            Answer::Submit(a) => {
                mem.submit(g, &mut ids, A, a).unwrap();
                r.settle(g);
                paid = true;
                break;
            }
            _ => panic!("bad optional path {n}"),
        }
    }
    assert!(paid);
    assert!(g.is_creature(src) && g.obj(bear).tapped);
    assert_eq!(stat(g, src), if i == 61 { (4, 4) } else { (3, 4) });
    if i == 68 {
        r.attack(g, A, &[src], Target::Player(B));
        assert_eq!(count(g, &g.player(A).hand, WI), 1);
    }
}
fn owned(g: &Game, p: PlayerId, n: &str) -> usize {
    g.battlefield
        .iter()
        .filter(|&&c| g.obj(c).controller == p && g.obj(c).card.name == n)
        .count()
}
fn counters(g: &Game, id: ObjectId, k: &str) -> i32 {
    *g.obj(id)
        .counters
        .get(&CounterKind::Named(k.into()))
        .unwrap_or(&0)
}
fn flashback(g: &mut Game, r: &mut Run) {
    let spell = *g.player(A).graveyard.last().unwrap();
    let a = g
        .legal_actions_of_card(A, spell)
        .into_iter()
        .find(|a| matches!(a,Action::Cast{choices,..} if choices.flashback))
        .unwrap();
    submit(g, a);
    r.settle(g);
    assert_eq!(count(g, &g.player(A).exile, "Think Twice"), 1);
}
fn block(g: &mut Game, r: &mut Run, attacker: ObjectId, blockers: &[ObjectId]) {
    r.until(g, |g| {
        matches!(g.pending(), Decision::DeclareBlockers { .. })
    });
    submit(
        g,
        Action::DeclareBlockers {
            blocks: blockers.iter().map(|&b| (b, attacker)).collect(),
        },
    );
    r.settle(g);
}
fn menace(g: &Game, r: &mut Run, src: ObjectId) {
    let mut c = g.clone();
    r.until(&mut c, |g| {
        matches!(g.pending(), Decision::DeclareBlockers { .. })
    });
    let a = find(&c, OP);
    let b = find(&c, ME);
    assert!(c
        .clone()
        .submit(
            B,
            Action::DeclareBlockers {
                blocks: vec![(a, src)]
            }
        )
        .is_err());
    assert!(c
        .clone()
        .submit(
            B,
            Action::DeclareBlockers {
                blocks: vec![(a, src), (b, src)]
            }
        )
        .is_ok());
}
fn effect(g: &mut Game, r: &mut Run, src: ObjectId, n: &str) {
    use Keyword::*;
    let i = r.i;
    let obj = |x| Some(Target::Object(x));
    let opp = Target::Player(B);
    let h = hand(g, A);
    let held = |g: &Game, n: &str| count(g, &g.player(A).hand, n);
    let gy = |g: &Game, p| g.player(p).graveyard.len();
    let top = |g: &Game, p| {
        g.obj(*g.player(p).library.last().unwrap())
            .card
            .name
            .clone()
    };
    let enemy = find(g, OP);
    if matches!(i, 21 | 33) {
        assert_eq!(g.obj(src).attached_to, Some(enemy));
        if i == 33 {
            assert_eq!(stat(g, enemy), (0, 2))
        } else {
            assert_eq!(tokens(g, n), 1)
        }
        r.cast(g, A, SH, obj(enemy));
        if i == 33 {
            assert_eq!(held(g, n), 1);
            assert_eq!(grave(g, B, OP), 1)
        } else {
            let new = find(g, OP);
            assert_ne!(new, enemy);
            assert_eq!(g.obj(new).controller, A);
            assert_eq!(grave(g, A, n), 1)
        }
        return;
    }
    if i == 100 {
        return attack_event(g, r, src, n);
    }
    let bear = find(g, BE);
    let crow = find(g, CW);
    let end = |g: &mut Game, r: &mut Run| r.phase(g, A, Step::End);
    let upkeep = |g: &mut Game, r: &mut Run| r.phase(g, A, Step::Upkeep);
    let combat = |g: &mut Game, r: &mut Run| r.phase(g, A, Step::BeginCombat);
    match i {
        0 => {
            let m = find(g, ME);
            r.target = obj(m);
            combat(g, r);
            assert_eq!(stat(g, m), (3, 3));
            assert!(kw(g, m, Indestructible));
            r.next(g);
            assert_eq!(stat(g, m), (1, 1));
            assert!(!kw(g, m, Indestructible))
        }
        1 => {
            let mut c = g.clone();
            end(&mut c, r);
            assert_eq!(hand(&c, A), h);
            r.cast(g, A, BS, None);
            end(g, r);
            assert_eq!(held(g, ME), 1);
            assert_eq!(grave(g, A, "Forest"), 2);
            assert_eq!(top(g, A), WI)
        }
        2 => {
            assert_eq!(tapped(g), 3);
            r.target = obj(bear);
            land(g, r, A, "Forest");
            assert_eq!((plus(g, bear), plus(g, crow)), (2, 0))
        }
        4 => {
            for _ in 0..2 {
                r.cast(g, A, GG, obj(src));
                assert_eq!(plus(g, src), 1)
            }
            assert!(!kw(g, src, Flying))
        }
        6 => {
            let mut c = g.clone();
            r.next(&mut c);
            r.attack(&mut c, A, &[src], opp);
            menace(&c, r, src);
            r.cast(g, A, ME, None);
            assert_eq!(plus(g, src), 3);
            let m = find(g, "Ornithopter");
            r.target = obj(m);
            r.cast(g, A, "Murder", obj(src));
            assert_eq!(plus(g, m), 4)
        }
        7 => {
            upkeep(g, r);
            assert_eq!((plus(g, src), plus(g, bear)), (4, 2))
        }
        9 => {
            r.cast(g, B, SH, Some(Target::Player(A)));
            assert_eq!(life(g).0, 38);
            assert_eq!(grave(g, A, n), 1);
            let d = tok(g, "Dragon");
            assert_eq!(stat(g, d), (5, 5));
            assert!(kw(g, d, Flying))
        }
        10 => {
            assert!(tapped(g) > 1);
            r.phase(g, B, Step::Upkeep);
            assert_eq!(tapped(g), 0)
        }
        11 | 35 | 37 | 80 => {
            let mut c = g.clone();
            r.accept = false;
            upkeep(&mut c, r);
            assert_eq!(grave(&c, A, n), 1);
            r.accept = true;
            if i == 37 {
                let b = owned(g, B, "Mountain") + owned(g, B, "Island") + owned(g, B, "Forest");
                r.cast(g, A, SH, obj(enemy));
                assert_eq!(
                    owned(g, B, "Mountain") + owned(g, B, "Island") + owned(g, B, "Forest"),
                    b - 1
                )
            }
            upkeep(g, r);
            assert!(g.battlefield.contains(&src));
            match i {
                11 => assert_eq!(count(g, &g.player(A).exile, "Wind Drake"), 1),
                35 => assert_eq!(tapped(g), 1),
                37 => assert_eq!(tapped(g), 2),
                _ => assert_eq!(grave(g, A, "Mountain"), 1),
            }
        }
        12 => {
            land(g, r, A, "Forest");
            assert_eq!(stat(g, src), (3, 5));
            r.cast(g, A, n, None);
            assert_eq!(stat(g, src), (5, 7));
            r.next(g);
            assert_eq!(stat(g, src), (1, 3))
        }
        13 => {
            for _ in 0..2 {
                r.cast(g, A, BS, None)
            }
            r.target = obj(bear);
            combat(g, r);
            assert_eq!(stat(g, bear), (4, 2));
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&x| g.obj(x).attached_to == Some(bear))
                    .count(),
                2
            )
        }
        14 | 119 => {
            r.cast(g, A, SA, None);
            assert_eq!(life(g).0, 44);
            assert_eq!((plus(g, src), plus(g, bear)), (1, 0));
            if i == 14 {
                assert_eq!(plus(g, find(g, "Giant Spider")), 1)
            } else {
                assert!(kw(g, src, DoubleStrike))
            }
        }
        15 => {
            for _ in 0..2 {
                r.cast(g, A, BG, obj(bear));
                assert_eq!(plus(g, src), 3)
            }
            assert_eq!(plus(g, bear), 2)
        }
        16 => {
            combat(g, r);
            assert_eq!(held(g, ME), 1);
            assert_eq!(grave(g, A, "Forest"), 2)
        }
        18 => {
            upkeep(g, r);
            assert_eq!(held(g, CW), 1);
            assert!(!g.battlefield.contains(&crow))
        }
        20 => {
            assert!(g.obj(bear).tapped);
            r.target = obj(bear);
            r.cast(g, A, ME, None);
            assert!(!g.obj(bear).tapped)
        }
        22 | 84 => {
            r.target = obj(bear);
            r.cast(g, A, "Divination", None);
            assert_eq!(hand(g, A), 2);
            if i == 22 {
                assert_eq!(plus(g, bear), 4)
            } else {
                assert_eq!(g.obj(src).attached_to, Some(bear));
                assert_eq!(stat(g, bear), (3, 4))
            }
        }
        23 => {
            r.attack(g, A, &[bear], opp);
            assert!(kw(g, bear, DoubleStrike) && !kw(g, crow, DoubleStrike));
            r.next(g);
            assert!(!kw(g, bear, DoubleStrike))
        }
        24 => {
            let x = counters(g, src, "CHARGE");
            assert!(x > 0);
            upkeep(g, r);
            assert_eq!(life(g).0, 40 + x)
        }
        26 => {
            let k = owned(g, A, n);
            r.cast(g, A, BS, None);
            assert_eq!(life(g).1, 40 - k as i32)
        }
        27 => {
            for mode in 0..2 {
                let mut c = g.clone();
                r.mode = mode;
                r.cast(&mut c, A, ME, None);
                r.cast(&mut c, A, BS, None);
                assert_eq!(tokens(&c, "Soldier"), if mode == 0 { 2 } else { 0 });
                assert_eq!((plus(&c, bear), plus(&c, src)), (mode as i32, mode as i32))
            }
        }
        28 => {
            upkeep(g, r);
            assert_eq!(life(g), (41, 39))
        }
        30 => {
            let m = find(g, "Merfolk Spy");
            assert_eq!(stat(g, m), (2, 2));
            r.attack(g, A, &[m], opp);
            assert!(g.obj(m).tapped);
            r.target = obj(m);
            end(g, r);
            assert!(!g.obj(m).tapped)
        }
        32 | 34 | 38 | 43 | 62 | 124 | 125 => {
            if i == 32 {
                assert_eq!(stat(g, src), (4, 2))
            }
            r.cast(g, A, if i == 34 { "Lightning Bolt" } else { SH }, obj(src));
            assert_eq!(grave(g, A, n), 1);
            match i {
                32 => assert_eq!(stat(g, tok(g, "Horror")), (3, 2)),
                38 => {
                    let a = tok(g, "Army");
                    assert_eq!(plus(g, a), 1);
                    assert!(g.characteristics(a).types.has_subtype("Orc"))
                }
                43 => assert_eq!(stat(g, tok(g, "Elf")), (1, 1)),
                62 => assert_eq!(held(g, "Plains"), 1),
                _ => assert_eq!(
                    held(
                        g,
                        match i {
                            34 => "Shivan Dragon",
                            124 => "Llanowar Elves",
                            _ => n,
                        }
                    ),
                    1
                ),
            }
        }
        39 | 81 => {
            let card = g.player(A).hand[0];
            if i == 39 {
                r.cast(g, A, "Test Journey", None);
                assert_eq!(held(g, "Plains"), 1)
            } else {
                let a = g
                    .legal_actions_of_card(A, card)
                    .into_iter()
                    .find(|a| matches!(a,Action::Cast{choices,..} if choices.face.is_some()))
                    .unwrap();
                submit(g, a);
                r.settle(g);
                assert_eq!(life(g).0, 44);
                assert_eq!(count(g, &g.player(A).exile, "Test Journey"), 1)
            }
        }
        40 => {
            for p in [B, A] {
                r.phase(g, p, Step::Main1);
                assert_eq!(g.player(p).pool.counts(), [0, 0, 0, 0, 2, 0])
            }
        }
        41 => {
            r.attack(g, B, &[enemy], Target::Player(A));
            r.target = obj(enemy);
            block(g, r, enemy, &[src]);
            assert_eq!(g.obj(enemy).damage, 1)
        }
        44 => {
            r.cast(g, A, BG, obj(bear));
            end(g, r);
            assert_eq!(plus(g, src), 1);
            r.phase(g, B, Step::End);
            assert_eq!(plus(g, src), 1)
        }
        46 | 95 | 111 => {
            assert_eq!(g.obj(src).attached_to, Some(bear));
            if i == 46 {
                upkeep(g, r);
                assert_eq!(stat(g, tok(g, BE)), (2, 2))
            }
            if i == 95 {
                assert_eq!(stat(g, bear), (5, 5));
                assert!(kw(g, bear, Trample));
                upkeep(g, r);
                assert_eq!(grave(g, A, CW), 1)
            }
            if i == 111 {
                r.target = obj(enemy);
                r.attack(g, A, &[bear], opp);
                r.phase(g, A, Step::Main2);
                assert_eq!(count(g, &g.player(B).hand, OP), 1)
            }
            if i != 95 {
                r.cast(g, A, SH, obj(bear));
                assert_eq!(grave(g, A, n), 1)
            }
        }
        47 => {
            r.target = obj(*g.player(A).graveyard.last().unwrap());
            upkeep(g, r);
            let ink = tok(g, "Inkling");
            assert!(kw(g, ink, Flying));
            assert_eq!(stat(g, ink), (3, 1));
            assert_eq!(grave(g, A, BS), 0)
        }
        49 => {
            let mut c = g.clone();
            end(&mut c, r);
            assert_eq!(life(&c), (40, 40));
            r.cast(g, A, "Palace Sentinels", None);
            assert_eq!(g.monarch(), Some(A));
            end(g, r);
            assert_eq!(life(g), (41, 39))
        }
        53 => {
            let card = g.player(A).hand[0];
            let mut a = Action::cast(card, vec![opp]);
            if let Action::Cast {
                ref mut choices, ..
            } = a
            {
                choices.x = 3
            }
            submit(g, a);
            r.settle(g);
            assert_eq!(life(g).1, 37);
            assert_eq!(hand(g, A), 1);
            assert_eq!(top(g, A), ME)
        }
        54 => {
            r.cast(g, A, "Wrath of God", None);
            assert_eq!(count(g, &g.player(A).exile, n), 1);
            assert_eq!(owned(g, A, BE) + owned(g, A, CW), 2);
            assert_eq!(grave(g, A, BA), 1);
            assert_eq!(grave(g, B, OP), 1)
        }
        55 => {
            r.cast(g, B, SH, obj(src));
            let new = find(g, n);
            assert_ne!(new, src);
            assert_eq!(plus(g, new), 1);
            assert_eq!(life(g).1, 39)
        }
        56 => {
            let w = find(g, "Elvish Warrior");
            r.attack(g, A, &[bear], opp);
            assert_eq!(stat(g, w), (4, 3));
            assert!(kw(g, w, Trample));
            assert_eq!(stat(g, bear), (2, 2));
            r.next(g);
            assert_eq!(stat(g, w), (2, 3));
            assert!(!kw(g, w, Trample))
        }
        58 => {
            r.cast(g, A, ME, None);
            assert_eq!(life(g).0, 40);
            r.cast(g, A, SH, Some(opp));
            assert_eq!(life(g), (41, 38))
        }
        59 => {
            end(g, r);
            assert_eq!(hand(g, A), 0);
            assert_eq!(grave(g, A, WI), 1);
            r.next(g);
            assert_eq!(hand(g, A), 2)
        }
        60 | 65 => {
            for id in [bear, crow] {
                r.cast(g, A, SH, obj(id));
                assert_eq!(tokens(g, if i == 60 { "Treasure" } else { "Clue" }), 1)
            }
            if i == 60 {
                assert_eq!(stat(g, src), (2, 2))
            }
        }
        61 => {
            r.attack(g, A, &[bear], opp);
            assert_eq!(grave(g, A, ME), 1);
            assert_eq!(stat(g, tok(g, "Soldier")), (1, 1));
            assert_eq!(hand(g, A), h)
        }
        64 => {
            r.cast(g, A, BG, obj(src));
            assert_eq!(plus(g, src), 1);
            assert_eq!(stat(g, tok(g, "Beast")), (4, 4))
        }
        66 => {
            land(g, r, A, "Tranquil Cove");
            assert!(!g.obj(find(g, "Tranquil Cove")).tapped);
            r.attack(g, A, &[bear], opp);
            assert_eq!(tokens(g, "Lander"), 1)
        }
        68 => {
            assert_eq!(g.crew_need(src), Some(2));
            assert!(!g.is_creature(src));
        }
        69 => {
            let mut c = g.clone();
            r.accept = false;
            r.cast(&mut c, A, SH, obj(enemy));
            assert_eq!(hand(&c, A), 0);
            r.accept = true;
            r.cast(g, A, SH, obj(enemy));
            assert_eq!(hand(g, A), 1);
            assert_eq!(tapped(g), 5)
        }
        70 => {
            r.target = Some(opp);
            land(g, r, A, "Forest");
            assert_eq!(life(g).1, 39)
        }
        72 => {
            r.cast(g, A, "Iron Fist, Hero for Hire", None);
            assert_eq!(held(g, "Plains"), 1)
        }
        75 => {
            let card = *g.player(A).graveyard.last().unwrap();
            r.target = obj(card);
            r.cast(g, A, WI, None);
            let mut a = Action::cast(card, vec![opp]);
            if let Action::Cast {
                ref mut choices, ..
            } = a
            {
                choices.flashback = true
            }
            submit(g, a);
            r.settle(g);
            assert_eq!(life(g).1, 38);
            assert_eq!(count(g, &g.player(A).exile, SH), 1)
        }
        76 => {
            r.attack(g, B, &[enemy], Target::Player(A));
            r.phase(g, A, Step::Main1);
            r.target = obj(enemy);
            r.cast(g, A, CW, None);
            assert_eq!(tapped(g), 1);
            r.phase(g, B, Step::Main1);
            assert!(g.obj(enemy).tapped);
            r.next(g);
            r.phase(g, B, Step::Main1);
            assert!(!g.obj(enemy).tapped)
        }
        78 => {
            r.attack(g, A, &[bear], opp);
            r.phase(g, A, Step::Main2);
            assert_eq!(hand(g, B), 2);
            assert_eq!(gy(g, B), 2)
        }
        82 => {
            r.cast(g, A, SH, obj(bear));
            assert_eq!(stat(g, tok(g, "Zombie")), (2, 2));
            r.cast(g, A, SH, obj(enemy));
            assert_eq!(count(g, &g.player(A).exile, n), 1)
        }
        83 => {
            let before = g.battlefield.len();
            end(g, r);
            assert_eq!(g.battlefield.len(), before + 2);
            assert_eq!(hand(g, A), 0);
            assert_eq!(grave(g, A, ME), 1)
        }
        86 => {
            assert_eq!(plus(g, src) + tokens(g, "Servo") as i32, 1);
            r.cast(g, A, SH, obj(bear));
            assert_eq!(life(g).1, 39)
        }
        87 | 99 | 109 => {
            r.target = Some(opp);
            flashback(g, r);
            match i {
                87 => {
                    assert_eq!(life(g).1, 38);
                    assert_eq!(hand(g, B), 3);
                    assert_eq!(gy(g, B), 2);
                    assert_eq!(plus(g, src), 1)
                }
                99 => assert_eq!(stat(g, tok(g, "Spirit")), (4, 2)),
                _ => assert_eq!(hand(g, A), 2),
            }
        }
        88 => {
            r.cast(g, A, ME, None);
            assert_eq!(plus(g, bear), 3)
        }
        91 => {
            r.cast(g, A, ME, None);
            assert_eq!(held(g, SH) + held(g, WI), 0);
            assert_eq!(held(g, "Plains") + held(g, "Forest"), 2)
        }
        92 => {
            combat(g, r);
            assert_eq!(stat(g, src), (5, 5));
            assert!(kw(g, src, Trample));
            r.next(g);
            assert_eq!(stat(g, src), (3, 3));
            assert!(!kw(g, src, Trample))
        }
        93 => {
            upkeep(g, r);
            assert_eq!(hand(g, B), 3);
            assert_eq!(gy(g, B), 2)
        }
        94 => {
            for _ in 0..2 {
                r.cast(g, A, "Necrogen Mists", None);
                assert_eq!(tokens(g, "Necrogen Mists"), 1)
            }
        }
        96 => {
            r.next(g);
            assert_eq!(hand(g, A), 3);
            assert_eq!(stat(g, src), (3, 3))
        }
        97 | 120 => {
            assert!(g.obj(bear).tapped);
            let before = tapped(g);
            if i == 97 {
                r.cast(g, A, ME, None)
            } else {
                end(g, r)
            }
            assert_eq!(tapped(g), before - 1);
            assert!(!g.obj(bear).tapped)
        }
        98 => {
            let c = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).controller == B && g.obj(id).card.name == "Island")
                .unwrap();
            submit(g, Action::Pass);
            r.mana(g, c);
            assert_eq!(grave(g, B, "Island"), 1)
        }
        102 => {
            r.cast(g, A, IS, None);
            assert_eq!(held(g, "Plains"), 1)
        }
        103 => {
            for mode in 0..2 {
                r.mode = mode;
                let mut c = g.clone();
                land(&mut c, r, A, "Forest");
                if mode == 0 {
                    assert_eq!(stat(&c, tok(&c, "Kor")), (1, 1))
                } else {
                    assert_eq!(stat(&c, bear), (3, 3));
                    r.next(&mut c);
                    assert_eq!(stat(&c, bear), (2, 2))
                }
            }
        }
        106 => {
            r.cast(g, A, BA, None);
            assert_eq!(plus(g, src), 1);
            assert_eq!(stat(g, tok(g, "Squirrel")), (1, 1))
        }
        107 => {
            let m = find(g, "Merfolk Spy");
            r.attack(g, A, &[m], opp);
            r.phase(g, A, Step::Main2);
            assert_eq!(hand(g, A), 1)
        }
        108 => {
            r.cast(g, A, ME, None);
            assert_eq!(top(g, A), "Forest");
            r.cast(g, A, GG, obj(bear));
            assert_eq!(held(g, "Forest"), 1)
        }
        112 => {
            for mode in 0..3 {
                let mut c = g.clone();
                r.mode = mode;
                r.target = obj(find(g, BS));
                r.cast(&mut c, A, ME, None);
                match mode {
                    0 => assert_eq!(grave(&c, B, BS), 1),
                    1 => assert_eq!(owned(&c, A, "Plains"), 4),
                    _ => assert_eq!(life(&c).0, 44),
                }
            }
        }
        115 => {
            r.cast(g, A, "Shimmer Myr", None);
            assert_eq!(life(g).1, 39);
            assert_eq!(hand(g, A), 1)
        }
        116 => {
            r.cast(g, A, ME, None);
            assert_eq!(life(g).0, 38);
            r.cast(g, B, SH, Some(Target::Player(A)));
            assert_eq!(life(g), (36, 38))
        }
        117 => {
            upkeep(g, r);
            assert_eq!(hand(g, A), 1)
        }
        118 => {
            upkeep(g, r);
            assert_eq!(stat(g, tok(g, n)), (0, 1))
        }
        121 => {
            upkeep(g, r);
            assert_eq!(gy(g, A), 4);
            assert_eq!(hand(g, A), 1);
            assert!(
                [BE, WI, BA, "Wind Drake"].contains(&g.obj(g.player(A).hand[0]).card.name.as_str())
            )
        }
        _ => attack_event(g, r, src, n),
    }
}
fn attack_event(g: &mut Game, r: &mut Run, src: ObjectId, n: &str) {
    let i = r.i;
    let enemy = find(g, OP);
    let obj = |id| Some(Target::Object(id));
    let opp = Target::Player(B);
    r.next(g);
    match i {
        17 | 57 | 100 => r.target = obj(enemy),
        51 => {
            // A normal return and a cast both remove exactly one card from the graveyard.
            let mut normal = g.clone();
            let raised = g.player(A).graveyard[0];
            r.cast(&mut normal, A, "Raise Dead", obj(raised));
            assert_eq!(normal.track.left_graveyard, vec![raised]);
            r.phase(&mut normal, A, Step::End);
            assert_eq!(life(&normal).1, 38);
            let mut control = g.clone();
            r.phase(&mut control, A, Step::End);
            assert_eq!(life(&control).1, 40);
            let old = *g.player(A).graveyard.last().unwrap();
            flashback(g, r);
            assert_eq!(g.track.left_graveyard, vec![old]);
        }
        52 => {
            r.cast(g, A, ME, None);
            assert_eq!(life(g).1, 39)
        }
        63 => {
            r.cast(g, A, SH, obj(enemy));
            assert_eq!(plus(g, src), 1)
        }
        67 => {
            r.cast(g, A, BG, obj(src));
            r.target = Some(opp)
        }
        71 | 110 => r.target = obj(*g.player(A).graveyard.last().unwrap()),
        105 => {
            let m = find(g, ME);
            r.cast(g, A, SH, obj(m));
            assert_eq!(life(g).1, 39)
        }
        123 => {
            r.cast(g, A, "Voldaren Epicure", None);
            assert_eq!(tokens(g, "Blood"), 1)
        }
        _ => (),
    }
    let h = hand(g, A);
    let b = hand(g, B);
    let p = stat(g, src).0;
    let attack = if i == 19 {
        vec![src, find(g, BE)]
    } else {
        vec![src]
    };
    r.attack(g, A, &attack, opp);
    if matches!(i, 19 | 104) {
        menace(g, r, src)
    }
    let hit = |g: &mut Game, r: &mut Run| r.phase(g, A, Step::Main2);
    let held = |g: &Game, n: &str| count(g, &g.player(A).hand, n);
    match i {
        3 => {
            assert_eq!(hand(g, A), h + 3);
            assert_eq!(counters(g, src, "STUN"), 3);
            hit(g, r);
            r.cast(g, A, "Aegis Turtle", None);
            assert_eq!(counters(g, src, "STUN"), 2);
            assert!(g.obj(src).tapped)
        }
        5 => assert_eq!(life(g), (43, 37)),
        8 => {
            hit(g, r);
            assert_eq!(owned(g, A, "Forest"), 3);
            assert_eq!(grave(g, A, ME), 1)
        }
        17 => {
            assert_eq!(stat(g, enemy), (1, 1));
            r.next(g);
            assert_eq!(stat(g, enemy), (2, 2))
        }
        19 => assert_eq!(life(g).1, 38),
        25 => {
            hit(g, r);
            assert_eq!(stat(g, tok(g, n)), (4, 4))
        }
        29 => {
            hit(g, r);
            assert_eq!(life(g).1, 38);
            assert_eq!(tokens(g, "Junk"), 2)
        }
        31 => {
            hit(g, r);
            assert_eq!(grave(g, A, "Forest"), 0);
            assert_eq!(owned(g, A, "Forest"), 3);
            assert_eq!(tapped(g), 2);
            assert_eq!(grave(g, A, ME), 1)
        }
        36 => {
            hit(g, r);
            assert_eq!(grave(g, A, CW), 1)
        }
        42 | 48 | 73 | 74 | 113 => {
            let blockers = if matches!(i, 48 | 74) {
                vec![enemy, find(g, ME)]
            } else {
                vec![enemy]
            };
            block(g, r, src, &blockers);
            match i {
                42 => assert_eq!(g.obj(*g.player(B).library.last().unwrap()).card.name, OP),
                48 => assert_eq!(stat(g, src), (9, 8)),
                73 => assert_eq!(stat(g, src), (3, 3)),
                74 => assert_eq!(stat(g, src), (4, 4)),
                _ => assert_eq!(hand(g, B), b - 1),
            }
            if matches!(i, 48 | 73 | 74) {
                r.next(g);
                assert_eq!(stat(g, src).0, p)
            }
        }
        45 => assert_eq!(life(g).1, 38),
        50 => {
            assert_eq!(stat(g, src), (2, 3));
            assert_eq!(stat(g, tok(g, n)), (2, 3));
            r.next(g);
            assert_eq!(stat(g, src), (1, 3))
        }
        51 => {
            assert_eq!(plus(g, src), 1);
            hit(g, r);
            assert_eq!(life(g).1, 37);
            r.phase(g, A, Step::End);
            assert_eq!(life(g).1, 34);
            r.phase(g, B, Step::End);
            assert_eq!(life(g).1, 34);
            assert!(g.track.left_graveyard.is_empty())
        }
        52 => {
            let t = tok(g, "Goblin");
            assert!(g.obj(t).tapped && g.combat.as_ref().unwrap().attackers.contains(&(t, opp)));
            assert_eq!(life(g).1, 38)
        }
        57 => {
            assert!(!g.can_block(enemy, src));
            assert!(g.can_block(find(g, ME), src))
        }
        63 => {
            hit(g, r);
            assert_eq!(plus(g, src), 2)
        }
        67 => assert_eq!(life(g), (40 - p, 40 - p)),
        71 => {
            assert_eq!(grave(g, A, BS), 0);
            assert_eq!(owned(g, A, BS), 1)
        }
        77 => {
            assert_eq!(stat(g, src), (4, 4));
            r.next(g);
            assert_eq!(stat(g, src), (2, 2))
        }
        79 => {
            hit(g, r);
            assert_eq!(held(g, n), 1);
            assert!(!g.battlefield.contains(&src))
        }
        85 => assert_eq!(life(g).1, 39),
        89 => {
            hit(g, r);
            assert_eq!(owned(g, A, BA), 1);
            assert_eq!(owned(g, A, "Forest"), 3)
        }
        90 => {
            hit(g, r);
            assert_eq!(owned(g, A, BA), 1);
            assert_eq!(g.obj(find(g, BA)).owner, B)
        }
        100 => {
            assert_eq!(p, 12);
            assert_eq!(grave(g, B, OP), 1);
            assert_eq!(life(g).1, 40 - (p - 2))
        }
        101 => {
            hit(g, r);
            assert_eq!(grave(g, B, CW), 1)
        }
        104 => {
            assert_eq!(owned(g, A, "Forest"), 3);
            assert_eq!(tapped(g), 2);
            assert_eq!(tokens(g, "Goblin"), 0)
        }
        105 => {
            assert_eq!(stat(g, src), (2, 1));
            r.next(g);
            assert_eq!(stat(g, src), (1, 1))
        }
        110 => {
            assert_eq!(count(g, &g.player(A).exile, "Forest"), 1);
            let t = tok(g, "Romulan");
            assert_eq!(stat(g, t), (2, 2));
            assert!(g.obj(t).tapped)
        }
        114 => {
            hit(g, r);
            assert_eq!(hand(g, B), b - 1)
        }
        122 => {
            hit(g, r);
            assert_eq!(hand(g, A), h);
            assert_eq!(grave(g, A, "Forest"), 2)
        }
        123 => {
            assert_eq!(tokens(g, "Blood"), 0);
            assert_eq!(plus(g, src), 1);
            assert_eq!(hand(g, A), h + 1)
        }
        126 => {
            for id in [src, find(g, BE), find(g, CW), find(g, BA)] {
                assert_eq!(plus(g, id), 1)
            }
        }
        _ => unreachable!("{i} {n}"),
    }
}
