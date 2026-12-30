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
// The trigger lane occupies the contiguous, frozen sequence 6867 through 6999.
fn index(row: &Value) -> u64 {
    row["seq"].as_u64().unwrap() - 6867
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
            Decision::Arrange { cards, .. } if matches!(self.i, 47) => Action::Arrange {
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
                    3 => "Aether Sting",
                    37 | 49 | 14 | 84 => BE,
                    13 => "Forest",
                    54 => ME,
                    77 => "Rat Colony",
                    _ => "Plains",
                };
                options.sort_by_key(|&x| g.obj(x).card.name != wanted);
                options.truncate(max);
                Action::PickCards { cards: options }
            }
            Decision::PickTargets { options, max, .. } if matches!(self.i, 61 | 98) => {
                Action::PickTargets {
                    targets: options.into_iter().take(max).collect(),
                }
            }
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::ChooseSticker,
                ..
            } => Action::PickOptions { picks: vec![0] },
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
const GR: &str = "Goblin Raider";
const KI: &str = "Knight Errant";
const MK: &str = "Merfolk Spy";
const M: &str = "Murder";
const DV: &str = "Divination";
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

pub(super) fn prepare(g: &mut Game, row: &Value) {
    if index(row) == 9 {
        let enemy = find(g, OP);
        std::sync::Arc::make_mut(&mut g.objects[enemy.0 as usize]).tapped = true;
    }
}
pub(super) fn pick(_: &Game, _: &Value, _: &practice::Menu, _: &Selection) -> Option<usize> {
    None
}
pub(super) fn resolved(g: &Game, row: &Value) {
    let src = source(g, row);
    assert_eq!(g.obj(src).controller, A);
    if matches!(index(row), 36 | 37 | 118 | 130) {
        assert!(g.obj(src).attached_to.is_some());
    }
}
pub(super) fn activate(mut g: Game, row: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    super::super::stride_tests::trigger::branch(row, frames, replies);
    if matches!(index(row), 38 | 55 | 56 | 59 | 67 | 83 | 92 | 106) {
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
    resolved(&g, row);
    let src = source(&g, row);
    assert_ne!(src, card);

    if !row["support"].as_array().unwrap().is_empty() || matches!(r.i, 5 | 7 | 37 | 118) {
        let mut f = row["fixture"].clone();
        let hand = f["players"][0]["hand"].as_array_mut().unwrap();
        hand.extend(row["support"].as_array().unwrap().clone());
        if r.i == 7 {
            hand.push(json!("Test Team"));
        }
        if r.i == 5 {
            hand.push(json!("Test Basri"));
        }
        let mut db = practice::catalog_db(&[
            "Name:Test Team\nManaCost:1\nTypes:Creature Warrior\nPT:2/2\nK:Teamwork:2",
            "Name:Test Basri\nManaCost:W\nTypes:Planeswalker Basri\nLoyalty:3",
        ]);
        g = scenario::build(&mut db, &serde_json::from_value(f).unwrap()).unwrap();
        prepare(&mut g, row);
        let target = match r.i {
            36 | 37 | 130 => Some(Target::Object(find(&g, BE))),
            118 => Some(Target::Object(find(&g, "Island"))),
            _ => None,
        };
        r.cast(&mut g, A, n, target);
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

    let bear = find(
        g,
        match i {
            67 => BA,
            83 => GR,
            _ => BE,
        },
    );
    r.cast(g, A, n, None);
    let src = find(g, n);
    r.next(g);
    ids.set_fixture(src, key);
    if matches!(i, 38 | 59 | 83 | 92) {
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
        equipment(g, &mut r, src, bear, n);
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

    assert_eq!(
        stat(g, src),
        match i {
            55 => (3, 2),
            67 => (5, 5),
            _ => (3, 4),
        }
    );
    if i != 55 {
        r.target = Some(Target::Object(bear));
        let hand_before = hand(g, A);
        let opp = Target::Player(B);
        if i == 106 {
            // The pilot remains the only eligible explorer even though another creature is available.
            assert!(g.obj(bear).tapped && !g.obj(find(g, CW)).tapped);
            r.until(g, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            submit(
                g,
                Action::DeclareAttackers {
                    attackers: vec![(src, opp)],
                },
            );
            r.until(g, |g| !g.stack.is_empty());
            assert_eq!(
                g.stack.last().unwrap().targets,
                vec![vec![Target::Object(bear)]]
            );
            r.settle(g);
        } else {
            r.attack(g, A, &[src], opp);
        }
        match i {
            56 => assert!(!g.obj(bear).tapped),
            67 => {
                assert_eq!(tokens(g, "Angel"), 2);
                for &(id, target) in &g.combat.as_ref().unwrap().attackers {
                    if id == src {
                        continue;
                    }
                    assert_eq!(target, opp);
                    assert!(
                        g.obj(id).token
                            && kw(g, id, Keyword::Flying)
                            && kw(g, id, Keyword::Vigilance)
                    );
                    assert_eq!(stat(g, id), (4, 4))
                }
                assert_eq!(g.combat.as_ref().unwrap().attackers.len(), 3);
            }
            106 => {
                assert_eq!(hand(g, A), hand_before + 1);
                assert_eq!(count(g, &g.player(A).hand, "Forest"), 1)
            }
            _ => unreachable!(),
        }
    }
}
fn equipment(g: &mut Game, r: &mut Run, src: ObjectId, bear: ObjectId, n: &str) {
    let opp = Target::Player(B);
    let h = hand(g, A);
    let y = g.player(A).graveyard.len();
    if r.i == 83 {
        assert!(kw(g, bear, Keyword::Haste));
        r.next(g);
        assert_eq!(plus(g, bear), 1);
        return;
    }
    r.attack(g, A, &[bear], opp);
    match r.i {
        38 => {
            assert_eq!(stat(g, bear), (3, 2));
            let t = tok(g, "Kor");
            assert!(g.obj(t).tapped && g.combat.as_ref().unwrap().attackers.contains(&(t, opp)));
            assert_eq!(stat(g, t), (1, 1));
        }
        59 => {
            r.phase(g, A, Step::Main2);
            assert_eq!(hand(g, A), h + 3);
            assert!(!g.battlefield.contains(&src));
            assert_eq!(grave(g, A, n), 1)
        }
        92 => {
            assert_eq!(stat(g, bear), (3, 2));
            assert_eq!(g.player(A).graveyard.len(), y + 2)
        }
        _ => unreachable!(),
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

    if i == 81 {
        assert_eq!(plus(g, src), 2);
        end_roaster(g, r);
        return;
    }
    let bear = find(g, BE);
    let crow = find(g, CW);
    let up = |g: &mut Game, r: &mut Run| r.phase(g, A, Step::Upkeep);
    let begin = |g: &mut Game, r: &mut Run| r.phase(g, A, Step::BeginCombat);
    let end = |g: &mut Game, r: &mut Run| r.phase(g, A, Step::End);
    let enemy = find(g, if i == 103 { WI } else { OP });
    let b = hand(g, B);
    match i {
        0 => {
            r.cast(g, A, SH, obj(bear));
            assert_eq!(plus(g, src), 1)
        }
        1 | 51 => {
            r.cast(g, A, "Mind Rot", Some(opp));
            assert_eq!(hand(g, B), b - 2);
            if i == 1 {
                assert_eq!(stat(g, src), (6, 6));
                assert!(kw(g, src, Fear));
                r.next(g);
                assert_eq!(stat(g, src), (2, 2));
                assert!(!kw(g, src, Fear))
            } else {
                assert_eq!(life(g).0, 42)
            }
        }
        2 => {
            for j in 1..=2 {
                r.cast(g, A, BS, None);
                assert_eq!(tokens(g, "Officer"), j);
                assert_eq!(stat(g, src), (j as i32, 3));
                assert_eq!(stat(g, tok(g, "Officer")), (1, 1))
            }
        }
        3 => {
            r.cast(g, A, SH, obj(src));
            assert_eq!(count(g, &g.player(A).exile, n), 1);
            assert_eq!(owned(g, A, "Aether Sting"), 1)
        }
        5 => {
            begin(g, r);
            assert_eq!(plus(g, src), 0);
            r.phase(g, A, Step::Main2);
            r.cast(g, A, "Test Basri", None);
            r.next(g);
            begin(g, r);
            assert_eq!(plus(g, src), 1)
        }
        6 | 100 => {
            r.phase(g, B, Step::Main1);
            r.cast(g, B, if i == 6 { ME } else { "Boros Recruit" }, None);
            assert_eq!(life(g), if i == 6 { (40, 39) } else { (41, 40) })
        }
        7 => {
            let team = g.player(A).hand[0];
            let act = g
                .legal_actions_of_card(A, team)
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..}if choices.tap==vec![src]))
                .unwrap();
            submit(g, act);
            r.settle(g);
            assert!(g.obj(src).tapped);
            assert_eq!(plus(g, src), 1);
            assert_eq!(hand(g, A), h)
        }
        9 => {
            r.target = obj(enemy);
            r.cast(g, A, GG, obj(src));
            assert_eq!(g.obj(enemy).controller, A);
            assert!(!g.obj(enemy).tapped && kw(g, enemy, Haste));
            r.next(g);
            assert_eq!(g.obj(enemy).controller, B);
            assert!(!kw(g, enemy, Haste))
        }
        10 => {
            r.cast(g, A, SH, obj(bear));
            assert_eq!(life(g), (41, 39));
            r.cast(g, A, M, obj(src));
            assert_eq!(life(g), (42, 38))
        }
        12 => {
            r.target = obj(src);
            begin(g, r);
            assert_eq!(stat(g, src), (5, 3));
            r.next(g);
            assert_eq!(stat(g, src), (3, 3))
        }
        13 => {
            up(g, r);
            assert_eq!(grave(g, A, "Forest"), 0);
            assert_eq!(g.obj(g.player(A).library[0]).card.name, "Forest");
            assert!(g.battlefield.contains(&src))
        }
        14 => {
            assert_eq!(stat(g, src), (3, 3));
            up(g, r);
            assert_eq!(stat(g, src), (4, 4));
            assert!(!g.obj(src).tapped)
        }
        15 => {
            r.cast(g, A, SH, obj(src));
            assert_eq!(hand(g, B), b - 1)
        }
        18 => {
            r.cast(g, A, SH, Some(opp));
            assert_eq!(life(g), (42, 38))
        }
        19 => {
            r.cast(g, A, M, obj(src));
            assert_eq!(count(g, &g.player(A).exile, n), 1);
            for name in [BA, "Wind Drake"] {
                assert_eq!(grave(g, A, name), 0);
                assert_eq!(count(g, &g.player(A).library, name), 1)
            }
        }
        20 | 46 => {
            r.attack(g, A, &[bear], opp);
            r.target = Some(opp);
            block(g, r, bear, &[enemy]);
            assert_eq!(life(g).1, 39)
        }
        22 => {
            r.cast(g, A, M, obj(src));
            assert!(g.battlefield.contains(&bear));
            end(g, r);
            assert!(g.battlefield.is_empty())
        }
        23 => {
            r.next(g);
            assert!(!kw(g, src, Flying));
            r.cast(g, A, BG, obj(src));
            assert!(kw(g, src, Flying));
            r.attack(g, A, &[src], opp);
            r.phase(g, A, Step::Main2);
            assert_eq!(hand(g, A), h + 1);
            r.next(g);
            assert!(!kw(g, src, Flying))
        }
        25 => {
            r.attack(g, A, &[bear], opp);
            assert!(kw(g, bear, FirstStrike) && kw(g, bear, Menace));
            menace(g, r, bear);
            r.next(g);
            assert!(!kw(g, bear, FirstStrike) && !kw(g, bear, Menace))
        }
        27 => {
            r.cast(g, A, BA, None);
            assert_eq!(owned(g, A, BA), 2);
            assert_eq!(owned(g, B, BA), 1)
        }
        30 => {
            r.next(g);
            let mut ordinary = g.clone();
            r.mana(&mut ordinary, find(g, "Forest"));
            r.cast(&mut ordinary, A, "Llanowar Elves", None);
            assert_eq!(plus(&ordinary, find(&ordinary, "Llanowar Elves")), 0);

            r.mana(g, find(g, "Snow-Covered Forest"));
            let elf = g
                .player(A)
                .hand
                .iter()
                .copied()
                .find(|&id| g.obj(id).card.name == "Llanowar Elves")
                .unwrap();
            submit(g, Action::cast(elf, vec![]));
            assert_eq!(g.stack.len(), 2);
            r.until(g, |g| g.stack.len() == 1);
            let spell = g.stack[0].card.unwrap();
            assert_eq!(plus(g, spell), 0);
            r.settle(g);
            assert_eq!(plus(g, find(g, "Llanowar Elves")), 1)
        }
        33 => {
            r.phase(g, B, Step::Main1);
            let t = find(g, "Tundra");
            r.mana(g, t);
            assert_eq!(life(g).1, 39)
        }
        34 => {
            let y = gy(g, B);
            r.cast(g, A, SH, obj(enemy));
            assert_eq!(gy(g, B), y + 2);
            assert_eq!(grave(g, B, OP), 1)
        }
        35 => {
            r.attack(g, A, &[find(g, GR)], opp);
            r.phase(g, A, Step::Main2);
            assert_eq!(hand(g, B), b - 1)
        }
        36 => {
            assert_eq!(stat(g, bear), (5, 4));
            assert!(kw(g, bear, Trample));
            r.cast(g, A, ME, None);
            r.phase(g, B, Step::Upkeep);
            assert_eq!(grave(g, A, n), 1);
            assert_eq!(stat(g, bear), (2, 2));
            assert!(!kw(g, bear, Trample))
        }
        37 => {
            up(g, r);
            assert_eq!(owned(g, A, BE), 2)
        }
        38 | 56 | 59 | 67 | 83 | 92 | 106 => {
            assert!(!g.is_creature(src));
        } // The activation replay below also checks the resulting trigger.
        41 => {
            r.cast(g, A, SH, obj(bear));
            assert_eq!(count(g, &g.player(A).exile, BE), 1);
            up(g, r);
            assert_eq!(counters(g, find(g, BE), "FINALITY"), 1)
        }
        42 => {
            up(g, r);
            assert_eq!(grave(g, A, BE), 1);
            assert_eq!(grave(g, A, CW), 1);
            assert!(g.battlefield.contains(&enemy))
        }
        43 => {
            r.cast(g, A, SA, None);
            assert_eq!(plus(g, src), 1);
            assert_eq!(plus(g, bear), 0)
        }
        45 => {
            r.cast(g, A, SH, obj(src));
            assert_eq!((hand(g, A), hand(g, B)), (h + 1, b + 1))
        }
        47 => {
            let t = top(g, A);
            r.cast(g, A, GG, obj(bear));
            assert_eq!(plus(g, src), 1);
            assert_ne!(top(g, A), t)
        }
        50 => {
            up(g, r);
            assert_eq!(held(g, n), 1);
            assert!(!g.battlefield.contains(&src))
        }
        52 | 53 => {
            up(g, r);
            assert_eq!(life(g).0, if i == 52 { 11 } else { 8 });
            assert_eq!(hand(g, A), h + usize::from(i == 53))
        }
        54 => {
            r.cast(g, A, ME, None);
            assert_eq!(owned(g, A, ME), 2);
            assert_eq!(grave(g, A, ME), 0)
        }
        55 => {
            r.cast(g, A, BS, None);
            assert!(g.is_creature(src));
            assert_eq!(stat(g, src), (4, 3));
            r.next(g);
            assert!(!g.is_creature(src))
        }
        57 => {
            r.phase(g, B, Step::Upkeep);
            assert_eq!(grave(g, B, ME) + grave(g, B, BS), 1);
            up(g, r);
            assert_eq!(grave(g, A, ME), 1)
        }
        58 => {
            up(g, r);
            assert_eq!(owned(g, A, n), 2);
            assert_eq!(owned(g, B, n), 1)
        }
        62 => {
            r.target = obj(g.player(A).graveyard[0]);
            r.cast(g, A, SH, obj(src));
            assert_eq!(count(g, &g.player(A).exile, BA), 1)
        }
        63 => {
            r.target = obj(enemy);
            r.cast(g, A, BS, None);
            assert!(g.obj(enemy).tapped);
            r.mode = 1;
            r.cast(g, A, BS, None);
            assert!(kw(g, src, FirstStrike) && kw(g, src, Lifelink));
            r.mode = 2;
            r.cast(g, A, BS, None);
            let new = find(g, n);
            assert_ne!(new, src);
            assert!(g.obj(new).tapped && !kw(g, new, FirstStrike))
        }
        64 => {
            r.cast(g, A, "Raise Dead", obj(g.player(A).graveyard[0]));
            assert_eq!(tokens(g, "Zombie"), 1);
            let t = tok(g, "Zombie");
            assert_eq!(stat(g, t), (2, 2));
            assert!(kw(g, t, Flying))
        }
        65 => {
            begin(g, r);
            for id in [src, bear, crow] {
                assert_eq!(plus(g, id), 1)
            }
            r.next(g);
            begin(g, r);
            for id in [src, bear, crow] {
                assert_eq!(plus(g, id), 3)
            }
        }
        66 => {
            up(g, r);
            assert!((1..=6).contains(&stat(g, src).0));
            r.phase(g, B, Step::Main1);
            assert_eq!(stat(g, src), (0, 3))
        }
        69 => {
            r.next(g);
            r.attack(g, A, &[src], opp);
            r.phase(g, A, Step::Main2);
            assert_eq!(g.poison(B), 4);
            up(g, r);
            assert_eq!(tokens(g, "Insect"), 4);
            let t = tok(g, "Insect");
            assert!(kw(g, t, Infect));
            assert_eq!(stat(g, t), (1, 1))
        }
        70 => {
            r.cast(g, A, BS, None);
            let t = tok(g, "Drone");
            assert_eq!(stat(g, t), (1, 1));
            assert!(kw(g, t, Flying))
        }
        71 => {
            up(g, r);
            assert_eq!(life(g).0, 38)
        }
        73 => {
            r.cast(g, A, BA, None);
            assert_eq!(plus(g, src), 1);
            r.phase(g, B, Step::Main1);
            r.cast(g, B, SH, Some(Target::Player(A)));
            assert_eq!(hand(g, A), h)
        }
        74 => {
            r.cast(g, A, "Aether Sting", None);
            assert_eq!(grave(g, A, "Aether Sting"), 1)
        }
        75 => {
            r.cast(g, A, ME, None);
            assert_eq!(life(g).0, 38);
            r.cast(g, A, BA, None);
            assert_eq!(life(g).0, 38)
        }
        77 => {
            up(g, r);
            assert_eq!(held(g, "Rat Colony"), 1)
        }
        78 => {
            assert!(kw(g, src, FirstStrike));
            r.phase(g, B, Step::Main1);
            assert!(!kw(g, src, FirstStrike));
            assert_eq!(life(g).1, 39)
        }
        79 => {
            r.cast(g, A, DV, None);
            let t = tok(g, "Ape");
            assert_eq!(stat(g, t), (3, 3));
            assert!(kw(g, t, Haste))
        }
        80 => {
            r.next(g);
            r.cast(g, A, SA, None);
            assert_eq!(stat(g, src), (2, 5));
            r.target = obj(*g.player(A).graveyard.last().unwrap());
            r.attack(g, A, &[src], opp);
            assert_eq!(count(g, &g.player(A).exile, SA), 1);
            assert_eq!(life(g).0, 48);
            assert_eq!(stat(g, src), (4, 5))
        }
        82 => {
            r.attack(g, B, &[enemy], Target::Player(A));
            assert_eq!(gy(g, B), 3)
        }
        84 => {
            use mtg_engine::card::seat::{StickerKind, StickerSpec};
            let mut sticker = g.clone();
            sticker.seat.sticker_sheets.insert(
                A,
                vec![vec![mtg_engine::seat::sticker::StickerEntry {
                    used: false,
                    spec: StickerSpec {
                        kind: StickerKind::Art,
                        word: None,
                        text: "art".into(),
                        tickets: 0,
                        pt: None,
                        keywords: vec![],
                        activated: vec![],
                        mana_abilities: vec![],
                        triggers: vec![],
                        statics: vec![],
                    },
                }]],
            );
            r.mode = 1;
            r.cast(&mut sticker, A, SH, obj(src));
            assert_eq!(sticker.stickers_on(bear).len(), 1);
            assert_eq!(sticker.tickets_of(A), 0);
            r.mode = 0;
            r.cast(g, A, SH, obj(src));
            assert_eq!(g.tickets_of(A), 2)
        }
        85 => {
            r.cast(g, A, BG, obj(src));
            let t = tok(g, "Kobold");
            assert_eq!(stat(g, t), (0, 1));
            r.next(g);
            r.attack(g, A, &[src, t], opp);
            assert_eq!(stat(g, t), (1, 1))
        }
        86 => {
            let mut no = g.clone();
            r.accept = false;
            up(&mut no, r);
            assert!(no.obj(src).tapped);
            r.accept = true;
            up(g, r);
            assert_eq!(life(g).0, 38);
            assert!(!g.obj(src).tapped)
        }
        87 => {
            begin(g, r);
            assert_eq!(plus(g, src), 1);
            assert_eq!((life(g).0, hand(g, A)), (39, h + 1));
            r.next(g);
            begin(g, r);
            assert_eq!((life(g).0, hand(g, A)), (37, h + 4))
        }
        89 => {
            for _ in 0..6 {
                up(g, r);
                if !g.battlefield.contains(&src) {
                    break;
                }
                r.next(g)
            }
            assert_eq!(held(g, n), 1)
        }
        90 | 91 => {
            r.target = if i == 90 { Some(opp) } else { obj(bear) };
            let x = tapped(g);
            r.cast(g, A, SA, None);
            assert_eq!(tapped(g) - x, if i == 90 { 4 } else { 3 });
            if i == 90 {
                assert_eq!(life(g), (44, 38))
            } else {
                assert_eq!(plus(g, bear), 1)
            }
        }
        95 => {
            r.target = obj(bear);
            let x = tapped(g);
            r.cast(g, A, BS, None);
            assert_eq!(tapped(g) - x, 2);
            assert!(kw(g, bear, DoubleStrike));
            assert_eq!(stat(g, src), (4, 3));
            r.next(g);
            assert!(!kw(g, bear, DoubleStrike));
            assert_eq!(stat(g, src), (3, 2))
        }
        96 => {
            let other = find(g, n);
            assert_ne!(other, src);
            r.attack(g, A, &[other], opp);
            assert_eq!(stat(g, other), (3, 3));
            r.phase(g, A, Step::Main2);
            assert_eq!(g.poison(B), 2)
        }
        97 => {
            let x = g
                .battlefield
                .iter()
                .copied()
                .find(|&id| g.obj(id).controller == A && g.obj(id).card.name == ME)
                .unwrap();
            r.cast(g, A, SH, obj(x));
            assert_eq!(stat(g, tok(g, "Servo")), (1, 1))
        }
        98 => {
            up(g, r);
            for name in ["Wind Drake", WI] {
                assert_eq!(plus(g, find(g, name)), 1)
            }
            assert_eq!(grave(g, A, BA), 1)
        }
        99 => {
            r.phase(g, B, Step::Main1);
            r.cast(g, B, SH, Some(opp));
            assert_eq!(life(g), (42, 38))
        }
        104 | 112 => {
            r.next(g);
            r.target = Some(opp);
            for j in 1..=2 {
                r.cast(g, A, SH, Some(opp));
                assert_eq!(counters(g, src, "CHARGE"), j)
            }
            if i == 104 {
                assert_eq!(life(g).1, 33)
            } else {
                let x = hand(g, A);
                r.attack(g, A, &[src], opp);
                r.phase(g, A, Step::Main2);
                assert_eq!(hand(g, A), x + 2)
            }
        }
        107 => {
            assert_eq!(stat(g, bear), (3, 2));
            for id in [bear, crow] {
                r.cast(g, A, SH, obj(id));
                assert_eq!(tokens(g, "Ally"), 1)
            }
            assert_eq!(stat(g, tok(g, "Ally")), (2, 1))
        }
        108 => {
            r.target = obj(g.player(A).graveyard[0]);
            end(g, r);
            assert_eq!(count(g, &g.player(A).exile, BA), 1);
            let t = tok(g, "Spirit");
            assert_eq!(plus(g, t), 1);
            assert!(kw(g, t, Flying))
        }
        113 => {
            r.phase(g, B, Step::Main1);
            r.cast(g, B, DV, None);
            assert_eq!(hand(g, A), h + 2)
        }
        114 => {
            r.cast(g, A, "Ashen-Skin Zubera", None);
            assert_eq!(life(g), (41, 39));
            r.target = obj(*g.player(A).graveyard.last().unwrap());
            r.cast(g, A, M, obj(src));
            assert_eq!(held(g, "Ashen-Skin Zubera"), 1)
        }
        116 => {
            r.cast(g, A, SH, obj(bear));
            r.cast(g, A, SH, obj(src));
            assert_eq!(tokens(g, "Zombie"), 2);
            assert_eq!(stat(g, tok(g, "Zombie")), (2, 2))
        }
        117 => {
            r.cast(g, A, DV, None);
            for id in [bear, src] {
                assert!(
                    kw(g, id, Flying)
                        && kw(g, id, Haste)
                        && kw(g, id, DoubleStrike)
                        && kw(g, id, Vigilance)
                )
            }
            r.next(g);
            assert!(!kw(g, bear, Flying))
        }
        118 => {
            let island = find(g, "Island");
            assert!(kw(g, island, Shroud));
            r.next(g);
            r.mana(g, island);
            assert_eq!(g.player(A).pool.total(), 2)
        }
        119 => {
            r.cast(g, A, SH, obj(src));
            assert_eq!(hand(g, A), h);
            assert_eq!(held(g, "Plains"), 1)
        }
        121 => {
            let x = tapped(g);
            r.cast(g, A, DV, None);
            assert_eq!(tapped(g) - x, 2);
            assert_eq!(hand(g, A), h + 2);
            r.cast(g, A, BS, None);
            assert_eq!(hand(g, A), h + 1)
        }
        123 => {
            let saw = find(g, ME);
            r.target = obj(saw);
            up(g, r);
            assert_eq!(counters(g, saw, "CHARGE"), 1)
        }
        125 => {
            r.next(g);
            for name in [KI, MK] {
                assert_eq!(plus(g, find(g, name)), 1)
            }
            assert_eq!(plus(g, src), 0)
        }
        127 => {
            let m = find(g, ME);
            r.target = obj(m);
            begin(g, r);
            assert_eq!(stat(g, m), (3, 1));
            r.phase(g, B, Step::Main1);
            assert_eq!(stat(g, m), (1, 1))
        }
        128 => {
            r.next(g);
            for j in 1..=5 {
                r.cast(g, A, BS, None);
                assert_eq!(plus(g, src), 2 * j)
            }
            r.attack(g, A, &[src], opp);
            assert!(kw(g, src, Trample))
        }
        129 => {
            r.target = obj(*g.player(A).graveyard.last().unwrap());
            up(g, r);
            assert_eq!(held(g, GR), 1)
        }
        130 => {
            r.cast(g, A, SH, obj(crow));
            assert_eq!(grave(g, A, BE), 1);
            assert_eq!(grave(g, A, n), 1)
        }
        132 => {
            r.cast(g, A, M, obj(src));
            assert_eq!(held(g, n), 1)
        }
        _ => attack_event(g, r, src, n),
    }
}

fn attack_event(g: &mut Game, r: &mut Run, src: ObjectId, n: &str) {
    use Keyword::*;
    let i = r.i;
    let opp = Target::Player(B);
    r.next(g);
    let bear = find(g, BE);
    let enemy = find(g, if i == 103 { WI } else { OP });
    let objective = match i {
        4 | 88 | 109 => find(g, BS),
        21 => bear,
        29 | 44 => src,
        101 => find(g, "Aether Sting"),
        131 => g.player(A).graveyard[0],
        _ => enemy,
    };
    if i != 61 {
        r.target = Some(Target::Object(objective));
    }
    let mut ids = vec![src];
    match i {
        17 => ids.push(find(g, MK)),
        21 => ids.push(bear),
        32 | 39 => ids.push(find(g, n)),
        _ => (),
    }
    let h = hand(g, A);
    let b = hand(g, B);
    let p = g.battlefield.len();
    r.attack(g, A, &ids, opp);
    let blocked = |g: &mut Game, r: &mut Run| block(g, r, src, &[enemy]);
    let hit = |g: &mut Game, r: &mut Run| r.phase(g, A, Step::Main2);
    match i {
        4 => {
            assert_eq!(grave(g, B, BS), 1);
            assert_eq!(hand(g, B), b + 1)
        }
        8 => {
            hit(g, r);
            assert_eq!(g.battlefield.len(), p - 1);
            assert_eq!(g.player(B).graveyard.len(), 2)
        }
        11 => {
            blocked(g, r);
            assert_eq!(hand(g, B), b - 1)
        }
        16 => {
            hit(g, r);
            assert_eq!(grave(g, B, OP), 1);
            assert_eq!(owned(g, B, ME), 1);
            assert!(g.battlefield.contains(&bear))
        }
        17 => {
            assert_eq!(stat(g, ids[1]), (2, 2));
            assert_eq!(hand(g, A), h + 1)
        }
        21 => {
            assert_eq!(stat(g, bear), (2, 4));
            assert!(!g.obj(bear).tapped)
        }
        24 => {
            menace(g, r, src);
            assert_eq!(stat(g, find(g, KI)), (3, 2));
            assert_eq!(stat(g, src), (3, 2))
        }
        26 => {
            menace(g, r, src);
            assert!(kw(g, find(g, "Elvish Warrior"), Menace));
            assert!(!kw(g, bear, Menace))
        }
        28 => {
            assert_eq!(life(g), (42, 38));
            assert_eq!(count(g, &g.player(A).hand, n), 1)
        }
        29 => assert_eq!(stat(g, src), (2, 3)),
        31 | 76 => {
            if i == 76 {
                menace(g, r, src)
            }
            assert_eq!(g.player(A).pool.total(), 1);
            hit(g, r);
            assert_eq!(g.player(A).pool.total(), 1);
            r.phase(g, B, Step::Main1);
            assert_eq!(g.player(A).pool.total(), 0)
        }
        32 | 39 => {
            for id in ids {
                assert_eq!(stat(g, id), if i == 32 { (3, 1) } else { (2, 2) })
            }
        }
        40 => {
            blocked(g, r);
            assert_eq!(hand(g, A), h + 1)
        }
        44 => assert!(!g.obj(src).tapped),
        48 => {
            assert_eq!(life(g).1, 36);
            assert!(g.battlefield.contains(&enemy))
        }
        49 => {
            assert_eq!(stat(g, src), (4, 3));
            assert_eq!(g.battlefield.len(), p - 1)
        }
        60 => {
            assert_eq!(stat(g, src), (4, 4));
            blocked(g, r);
            assert_eq!(stat(g, src), (5, 5))
        }
        61 => {
            assert_eq!(stat(g, src), (4, 2));
            assert_eq!(stat(g, bear), (1, 1));
            assert_eq!(stat(g, enemy), (1, 1))
        }
        68 => {
            assert_eq!(stat(g, src), (7, 5));
            assert_eq!(stat(g, bear), (4, 2))
        }
        72 | 102 => {
            block(g, r, src, &[find(g, ME)]);
            assert_eq!(grave(g, B, ME), 1)
        }
        88 | 101 | 109 => {
            hit(g, r);
            assert_eq!(grave(g, B, if i == 101 { "Aether Sting" } else { BS }), 1)
        }
        93 => {
            hit(g, r);
            assert_eq!(hand(g, B), b);
            assert_eq!(g.player(B).graveyard.len(), b + 1)
        }
        94 => {
            hit(g, r);
            assert_eq!(hand(g, A), h + 1)
        }
        103 => {
            r.next(g);
            assert!(g.obj(src).tapped);
            r.next(g);
            assert!(!g.obj(src).tapped)
        }
        105 => {
            hit(g, r);
            assert_eq!(plus(g, src), 1)
        }
        110 => {
            menace(g, r, src);
            assert_eq!(plus(g, enemy), 1)
        }
        111 => {
            assert_eq!(count(g, &g.player(B).hand, OP), 1);
            assert_eq!(tapped(g), 3)
        }
        115 => assert_eq!(life(g).1, 39),
        120 => {
            assert_eq!(hand(g, A), h + 1);
            r.next(g);
            assert_eq!(plus(g, src), 1)
        }
        122 => {
            menace(g, r, src);
            assert_eq!(life(g), (42, 38))
        }
        124 => assert_eq!(plus(g, src), 1),
        126 => {
            hit(g, r);
            assert_eq!(hand(g, B), b - 1)
        }
        131 => {
            let t = find(g, BA);
            assert!(g.obj(t).tapped && g.combat.as_ref().unwrap().attackers.contains(&(t, opp)))
        }
        _ => unreachable!("{i} {n}"),
    }
}

fn end_roaster(g: &mut Game, r: &mut Run) {
    r.phase(g, A, Step::End);
    assert_eq!(tokens(g, "Pest"), 2);
    r.cast(g, A, SH, Some(Target::Object(tok(g, "Pest"))));
    assert_eq!(life(g).0, 41);
}
