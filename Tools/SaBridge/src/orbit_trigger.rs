//! Batch 200. Resolve the client cast, then play through the triggering event.
use super::*;
use mtg_engine::{
    card::{CounterKind, Keyword},
    scenario, Step,
};
const BE: &str = "Runeclaw Bear";
const OP: &str = "Walking Corpse";

fn index(row: &Value) -> u64 {
    row["seq"].as_u64().unwrap()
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
}
impl Run {
    fn new(i: u64) -> Self {
        Self {
            i,
            target: Some(Target::Player(B)),
            accept: true,
        }
    }
    fn step(&mut self, g: &mut Game) {
        let p = g.pending().player().unwrap();

        let a = match g.pending() {
            Decision::Arrange { cards, .. } if matches!(self.i, 11334 | 11408 | 11813 | 11989) => {
                Action::Arrange {
                    piles: vec![vec![], cards],
                }
            }
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::TriggerMode,
                ..
            } => Action::PickOptions { picks: vec![0] },
            Decision::Priority { .. } if g.cast_window().is_some() => g
                .legal_actions(p)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .expect("declined free cast"),
            Decision::Priority { .. } => Action::Pass,
            Decision::DeclareAttackers { .. } | Decision::DeclareBlockers { .. } => {
                scenario::default_answer(g).unwrap().1
            }
            Decision::PickTargets { options, max, .. }
                if max > 0 && self.target.is_some_and(|v| options.contains(&v)) =>
            {
                Action::PickTargets {
                    targets: vec![self.target.unwrap()],
                }
            }
            Decision::PickCards {
                mut options, max, ..
            } => {
                options.truncate(max);
                Action::PickCards { cards: options }
            }
            Decision::PickTargets { options, max, .. } => Action::PickTargets {
                targets: options.into_iter().take(max).collect(),
            },
            Decision::PickOptions {
                purpose:
                    mtg_engine::decision::Purpose::Optional | mtg_engine::decision::Purpose::PayCost,
                ..
            } => Action::yes((p == A || self.i == 11847) && self.accept),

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
const ME: &str = "Memnite";
const BS: &str = "Bone Saw";
const SH: &str = "Shock";
const CH: &str = "Avian Changeling";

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
pub(super) fn check(mut g: Game, row: &Value) {
    if index(row) != 11391
        && row["fixture"]["players"][0]["hand"]
            .as_array()
            .unwrap()
            .len()
            > 1
    {
        let mut fx = row["fixture"].clone();
        fx["players"][0]["hand"] = json!([row["name"]]);
        g = scenario::build(
            &mut practice::catalog_db(&[]),
            &serde_json::from_value(fx).unwrap(),
        )
        .unwrap();
    }
    prepare(&mut g, row);
    let src = g.player(A).hand[0];
    let mut act = practice::bot(&g, A);
    if matches!(act,Action::Activate{source,..} if matches!(g.obj(source).card.name.as_str(),TERR|MAP))
    {
        submit(&mut g, act);
        Run::new(index(row)).settle(&mut g);
        act = practice::bot(&g, A);
    }

    assert!(
        matches!(act,Action::Cast{card,..} if card==src),
        "AI {act:?}"
    );
    submit(&mut g, act);
    for _ in 0..120 {
        if ready(&g) {
            return;
        }
        let who = g.pending().player().unwrap();
        let act = if matches!(g.pending(), Decision::Priority { .. }) && g.cast_window().is_none() {
            Action::Pass
        } else {
            practice::bot(&g, who)
        };
        submit(&mut g, act)
    }
    panic!("AI did not settle")
}
fn source(g: &Game, row: &Value) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| {
            g.obj(id).card.name == row["name"] && g.obj(id).moved_from.is_some() && !g.obj(id).token
        })
        .expect("cast permanent")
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
fn add(g: &mut Game, x: ObjectId, k: CounterKind) {
    std::sync::Arc::make_mut(&mut g.objects[x.0 as usize])
        .counters
        .insert(k, 1);
    g.refresh();
}
fn use_ability(g: &mut Game, r: &mut Run, id: ObjectId, on: ObjectId) {
    let a=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets.is_empty()||choices.targets.iter().flatten().any(|&t|t==Target::Object(on)))).expect("legal activation");
    submit(g, a);
    r.settle(g);
}
fn controlled(g: &Game, p: PlayerId) -> usize {
    g.battlefield
        .iter()
        .filter(|&&c| g.obj(c).controller == p)
        .count()
}
fn flash(g: &mut Game, r: &mut Run) {
    let id = *g
        .player(A)
        .graveyard
        .iter()
        .find(|&&c| g.obj(c).card.name == "Think Twice")
        .unwrap();
    let a = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| matches!(a,Action::Cast{choices,..} if choices.flashback))
        .unwrap();
    submit(g, a);
    r.settle(g);
    assert_eq!(count(g, &g.player(A).exile, "Think Twice"), 1)
}
fn lead(g: &mut Game, r: &mut Run) {
    let mut db = practice::catalog_db(&[
        "Name:Test Commander\nManaCost:G\nTypes:Legendary Creature Pirate\nPT:1/1\n",
    ]);
    let id = g.add_commander(A, db.get("Test Commander").unwrap());
    submit(g, Action::cast(id, vec![]));
    r.settle(g);
    assert!(g.is_commander(find(g, "Test Commander")))
}
const BA: &str = "Rumbling Baloth";
const GROW: &str = "Giant Growth";
const HP: &str = "Whitesun's Passage";
const FOREST: &str = "Forest";
const MAP: &str = "Expedition Map";
const TERR: &str = "Terramorphic Expanse";
const WING: &str = "Storm Crow";
const REAP: &str = "Altar's Reap";
const THINK: &str = "Think Twice";
fn counter(g: &Game, c: ObjectId, k: CounterKind) -> i32 {
    *g.obj(c).counters.get(&k).unwrap_or(&0)
}

fn land(g: &mut Game, r: &mut Run, p: PlayerId) {
    let card = *g
        .player(p)
        .hand
        .iter()
        .find(|&&id| g.obj(id).card.name == FOREST)
        .unwrap();
    submit(g, Action::PlayLand { card, back: false });
    r.settle(g)
}
fn activate_card(g: &mut Game, r: &mut Run, p: PlayerId, c: ObjectId) {
    let act = g
        .legal_actions_of_card(p, c)
        .into_iter()
        .find(|a| matches!(a, Action::Activate { .. }))
        .expect("ability");
    submit(g, act);
    r.settle(g)
}
const RA: &str = "Raise the Alarm";
const WALL: &str = "Wall of Stone";
const ANT: &str = "Glorious Anthem";
const DS: &str = "Disenchant";
fn by(g: &Game, n: &str, p: PlayerId) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == n && g.obj(id).controller == p)
        .expect(n)
}
fn library(g: &Game, p: PlayerId) -> &str {
    &g.obj(*g.player(p).library.last().unwrap()).card.name
}
fn find_hand(g: &Game, p: PlayerId, n: &str) -> ObjectId {
    *g.player(p)
        .hand
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .expect(n)
}
fn treasure(g: &mut Game, r: &mut Run) {
    let id = tok(g, "Treasure");
    let a = Action::ActivateMana {
        source: id,
        index: 0,
        color: Some(mtg_engine::mana::Color::B),
    };
    submit(g, a);
    r.settle(g);
    assert!(!g.battlefield.contains(&id))
}
pub(super) fn prepare(g: &mut Game, row: &Value) {
    let i = index(row);
    match i {
        11391 => Run::new(i).cast(g, A, THINK, None),
        11616 => add(g, find(g, BA), CounterKind::M1M1),
        11794 => Run::new(i).cast(g, B, M, Some(Target::Object(find(g, BE)))),
        11853 => {
            let id = find(g, BE);
            std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
            g.refresh()
        }
        _ => (),
    }
}
pub(super) fn activate(mut g: Game, row: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    let i = index(row);
    let r = &mut Run::new(i);
    let n = row["name"].as_str().unwrap();
    match i {
        11202 => {
            // Two stolen permanents fall short. A third one, acquired by the
            // Agent's own ability, turns on the draw at the very next end step.
            for thefts in 1..=2 {
                let mut f = row["fixture"].clone();
                f["players"][0]["hand"] = json!([n, "Act of Treason", "Act of Treason"]);
                f["players"][1]["battlefield"] = json!([BE, ME, OP]);
                let h = &mut scenario::build(
                    &mut practice::catalog_db(&[]),
                    &serde_json::from_value(f).unwrap(),
                )
                .unwrap();
                for v in [BE, ME].into_iter().take(thefts) {
                    r.cast(h, A, "Act of Treason", Some(Target::Object(find(h, v))));
                }
                r.target = Some(Target::Object(find(h, OP)));
                r.cast(h, A, n, None);
                assert_eq!(
                    h.battlefield
                        .iter()
                        .filter(|&&id| h.obj(id).owner == B && h.obj(id).controller == A)
                        .count(),
                    thefts + 1
                );
                let before = hand(h, A);
                r.phase(h, A, Step::End);
                assert_eq!(hand(h, A), before + if thefts == 2 { 3 } else { 0 })
            }
        }
        11235 => {
            let mut f = row["fixture"].clone();
            f["players"][0]["hand"] = json!([n, HP]);
            let h = &mut scenario::build(
                &mut practice::catalog_db(&[]),
                &serde_json::from_value(f).unwrap(),
            )
            .unwrap();
            r.cast(h, A, n, None);
            let mut decline = h.clone();
            r.accept = false;
            r.cast(&mut decline, A, HP, None);
            assert_eq!(life(&decline).0, 45);
            r.accept = true;
            r.cast(h, A, HP, None);
            assert_eq!(life(h).0, 46)
        }
        11271 => {
            let mut f = row["fixture"].clone();
            f["players"][1]["hand"] = json!([M, M]);
            let h = &mut scenario::build(
                &mut practice::catalog_db(&[]),
                &serde_json::from_value(f).unwrap(),
            )
            .unwrap();
            r.cast(h, A, n, None);
            let bear = find(h, BE);
            r.cast(h, B, M, Some(Target::Object(bear)));
            let back = *h
                .player(A)
                .graveyard
                .iter()
                .find(|&&id| h.obj(id).card.name == BE)
                .unwrap();
            r.target = Some(Target::Object(back));
            r.next(h);
            let x = source(h, row);
            r.cast(h, B, M, Some(Target::Object(x)));
            assert_eq!(grave(h, A, n), 1);
            assert_eq!(count(h, &h.battlefield, BE), 1);
            assert_eq!(grave(h, A, ME), 1)
        }
        11930 => {
            // Only the exact name matters for this search. The inert fixture is
            // deliberately confined to this scenario, outside the playable catalog.
            let mut db = practice::catalog_db(&["Name:TARDIS\nManaCost:2\nTypes:Artifact\n"]);
            for origin in ["graveyard", "library"] {
                let mut f = row["fixture"].clone();
                f["players"][0][origin]
                    .as_array_mut()
                    .unwrap()
                    .push(json!("TARDIS"));
                let h = &mut scenario::build(&mut db, &serde_json::from_value(f).unwrap()).unwrap();
                r.cast(h, A, n, None);
                assert_eq!(count(h, &h.player(A).hand, "TARDIS"), 1);
                assert_eq!(
                    grave(h, A, "TARDIS") + count(h, &h.player(A).library, "TARDIS"),
                    0
                )
            }
        }
        11307 | 11483 | 11914 | 12019 => {
            // The second trigger of each card is the blocking half of its ability.
            let mut fx = row["fixture"].clone();
            fx["players"][1]["battlefield"] = json!([ME]);
            let h = &mut scenario::build(
                &mut practice::catalog_db(&[]),
                &serde_json::from_value(fx).unwrap(),
            )
            .unwrap();
            r.cast(h, A, n, None);
            let x = source(h, row);
            let id = find(h, ME);
            r.attack(h, B, &[id], Target::Player(A));
            block(h, r, id, &[x]);
            if i == 11483 {
                assert_eq!(h.obj(x).controller, B);
                return;
            }
            r.phase(h, B, Step::Main2);
            match i {
                11307 => assert_eq!(grave(h, A, n), 1),
                11914 => assert_eq!(life(h).0, 39),
                _ => assert_eq!(counter(h, x, CounterKind::M1M1), 1),
            }
        }
        11348 => {
            let id = find(&g, BA);
            r.cast(&mut g, A, n, Some(Target::Object(id)));
            r.attack(&mut g, B, &[id], Target::Player(A));
            assert_eq!(grave(&g, B, BA), 1)
        }
        11454 => {
            let mut fx = row["fixture"].clone();
            fx["players"][0]["hand"] = json!([n, SH]);
            let h = &mut scenario::build(
                &mut practice::catalog_db(&[]),
                &serde_json::from_value(fx).unwrap(),
            )
            .unwrap();
            let act = h
                .legal_actions_of_card(A, h.player(A).hand[0])
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..}if choices.alt.is_some()))
                .expect("evoke");
            r.target = Some(Target::Object(find(h, BA)));
            submit(h, act);
            r.settle(h);
            assert_eq!(count(h, &h.player(A).exile, SH), 1);
            assert_eq!(grave(h, A, n), 1);
            assert_eq!(grave(h, A, BA), 1)
        }
        11492 | 11890 => {
            r.cast(&mut g, A, n, None);
            let x = source(&g, row);
            r.cast(&mut g, B, M, Some(Target::Object(x)));
            r.next(&mut g);
            assert_eq!(count(&g, &g.player(A).hand, n), 1);
            assert_eq!(grave(&g, A, "Plains"), if i == 11492 { 2 } else { 5 });
            if i == 11492 {
                assert_eq!(life(&g).0, 42)
            }
        }
        11522 => {
            let mut fx = row["fixture"].clone();
            fx["players"][0]["battlefield"]
                .as_array_mut()
                .unwrap()
                .push(json!(BE));
            let h = &mut scenario::build(
                &mut practice::catalog_db(&[]),
                &serde_json::from_value(fx).unwrap(),
            )
            .unwrap();
            let host = find(h, BE);
            let enemy = find(h, OP);
            let mut a = Action::cast(h.player(A).hand[0], vec![Target::Object(host)]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.bestow = true
            }
            submit(h, a);
            r.settle(h);
            let src = source(h, row);
            assert_eq!(h.obj(src).attached_to, Some(host));
            assert_eq!(stat(h, host), (5, 5));
            r.attack(h, A, &[host], Target::Player(B));
            assert!(h.obj(enemy).tapped);
            r.cast(h, B, M, Some(Target::Object(host)));
            assert_eq!(stat(h, src), (3, 3))
        }
        11865 => {
            r.cast(&mut g, A, n, None);
            let id = source(&g, row);
            r.cast(&mut g, B, DS, Some(Target::Object(id)));
            assert!(g.obj(tok(&g, "Powerstone")).tapped)
        }
        11932 => {
            r.cast(&mut g, A, n, None);
            let src = source(&g, row);
            let mut decline = g.clone();
            r.accept = false;
            r.next(&mut decline);
            assert_eq!(grave(&decline, A, n), 1);
            r.accept = true;
            r.next(&mut g);
            assert!(g.battlefield.contains(&src));
            assert_eq!(g.player(A).graveyard.len(), 1);
            assert_eq!(hand(&g, A), 2)
        }
        11212 | 11231 | 11252 | 11254 | 11391 | 11420 | 11471 | 11547 | 11647 | 11653 | 11654
        | 11708 | 11736 | 11767 | 11794 | 12022 => {
            let mut fx = row["fixture"].clone();
            let mine = &mut fx["players"][0];
            match i {
                11212 => mine["hand"] = json!([n, RA]),
                11471 | 11708 => mine["graveyard"] = json!([FOREST, BE, BS]),
                11547 => mine["battlefield"].as_array_mut().unwrap().push(json!(BE)),
                11647 => mine["battlefield"] = json!(["Plains", "Plains", "Plains"]),
                11653 => mine["battlefield"].as_array_mut().unwrap().push(json!(ME)),
                11420 | 12022 => fx["players"][1]["battlefield"] = json!([OP]),
                _ => (),
            }
            let h = &mut scenario::build(
                &mut practice::catalog_db(&[]),
                &serde_json::from_value(fx).unwrap(),
            )
            .unwrap();
            let target = if i == 11547 {
                Some(Target::Object(find(h, OP)))
            } else {
                None
            };
            r.cast(h, A, n, target);
            let id = source(h, row);
            match i {
                11212 => {
                    r.cast(h, A, RA, None);
                    assert_eq!(stat(h, tok(h, "Soldier")), (0, 1))
                }
                11231 | 11654 => {
                    let bear = find(h, BE);
                    r.attack(h, A, &[bear, find(h, ME)], Target::Player(B));
                    assert_eq!(plus(h, bear), 0);
                    assert_eq!(tokens(h, "Clue"), 0)
                }
                11252 | 11254 | 11736 | 11767 => {
                    r.phase(h, A, Step::BeginCombat);
                    match i {
                        11252 => assert!(!kw(h, id, Keyword::Menace)),
                        11254 => assert!(h.obj(id).attached_to.is_none()),
                        11736 => assert_eq!(plus(h, id), 0),
                        _ => assert_eq!(stat(h, id), (2, 1)),
                    }
                }
                11391 => assert_eq!(hand(h, A), 1),
                11420 | 12022 => {
                    r.next(h);
                    let old = hand(h, A);
                    r.attack(h, A, &[id], Target::Player(B));
                    block(h, r, id, &[find(h, OP)]);
                    assert_eq!(life(h), (40, if i == 11420 { 38 } else { 36 }));
                    assert_eq!(hand(h, A), old)
                }
                11471 | 11708 => {
                    r.phase(h, B, Step::Main1);
                    if i == 11471 {
                        assert_eq!(life(h).1, 39)
                    } else {
                        assert_eq!(plus(h, id), 1)
                    }
                }
                11547 => {
                    assert!(!h.can_block(find(h, OP), find(h, BE)));
                    assert!(kw(h, find(h, OP), Keyword::Menace))
                }
                11647 => assert_eq!(plus(h, id), 0),
                11653 => {
                    r.cast(h, B, M, Some(Target::Object(find(h, BE))));
                    r.cast(h, B, SH, Some(Target::Object(find(h, ME))));
                    assert_eq!(tokens(h, "Food"), 1)
                }
                11794 => {
                    assert_eq!(tokens(h, "Zombie"), 0);
                    super::super::stride_tests::trigger::branch(row, frames, replies)
                }
                _ => unreachable!(),
            }
        }
        11213 | 11221 | 11226 | 11299 | 11321 | 11720 | 11746 | 11773 | 11842 | 11965 => {
            super::super::stride_tests::trigger::branch(row, frames, replies)
        }
        11249 | 11482 | 11487 | 11582 | 11583 | 11714 | 11861 | 11867 | 11875 | 11921 | 11957 => {
            // Pair the client path with the opposite kicker decision.
            if i == 11861 {
                let a = g
                    .legal_actions_of_card(A, g.player(A).hand[0])
                    .into_iter()
                    .find(|a| matches!(a,Action::Cast{choices,..}if choices.kicked))
                    .unwrap();
                submit(&mut g, a);
                r.settle(&mut g);
                r.phase(&mut g, A, Step::End);
                assert_eq!(count(&g, &g.battlefield, n), 1)
            } else {
                r.cast(&mut g, A, n, None);
                let x = source(&g, row);
                match i {
                    11249 => assert_eq!(count(&g, &g.player(A).hand, ME), 1),
                    11482 => assert!(!kw(&g, x, Keyword::Haste)),
                    11487 => assert_eq!(count(&g, &g.battlefield, "Mana Confluence"), 1),
                    11582 => assert_eq!(g.obj(find(&g, OP)).controller, B),
                    11583 => assert_eq!(tokens(&g, "Soldier"), 0),
                    11714 => assert_eq!(count(&g, &g.battlefield, WING), 1),
                    11867 => assert_eq!(
                        count(&g, &g.battlefield, BE) + count(&g, &g.battlefield, OP),
                        2
                    ),
                    11875 => assert_eq!((hand(&g, A), grave(&g, A, "Plains")), (0, 3)),
                    11921 => {
                        let id = find(&g, BE);
                        r.attack(&mut g, A, &[id], Target::Player(B));
                        block(&mut g, r, id, &[])
                    }
                    _ => assert_eq!(count(&g, &g.battlefield, ANT), 1),
                }
            }
        }
        11904 => {
            // Choose to use cascade in this branch. The client path declines it.
            r.target = None;
            r.cast(&mut g, A, n, None);
            let id = find(&g, ME);
            assert_eq!(plus(&g, id), 3);
            assert_eq!(plus(&g, source(&g, row)), 3);
        }
        11776 => {
            // Float mana in response. No lands will remain to pay for Murder.
            let card = g.player(A).hand[0];
            submit(&mut g, Action::cast(card, vec![]));
            submit(&mut g, Action::Pass);
            for _ in 0..3 {
                let id = *g
                    .battlefield
                    .iter()
                    .find(|&&id| {
                        g.obj(id).controller == B
                            && g.obj(id).card.name == "Swamp"
                            && !g.obj(id).tapped
                    })
                    .unwrap();
                submit(
                    &mut g,
                    Action::ActivateMana {
                        source: id,
                        index: 0,
                        color: None,
                    },
                );
            }
            r.settle(&mut g);
            let id = source(&g, row);
            r.cast(&mut g, B, M, Some(Target::Object(id)));
            assert_eq!((controlled(&g, A), controlled(&g, B)), (15, 12));
            assert!(g
                .battlefield
                .iter()
                .all(|&id| g.obj(id).tapped && g.obj(id).owner == g.obj(id).controller))
        }
        11214 | 11530 => {
            let id = find(&g, OP);
            r.attack(&mut g, B, &[id], Target::Player(A));
            r.cast(&mut g, A, n, None);
            r.phase(&mut g, B, Step::Main2);
            assert_eq!(count(&g, &g.player(B).exile, OP), 1);
            assert_eq!(life(&g).0, if i == 11214 { 40 } else { 38 });
            if i == 11530 {
                let x = find(&g, n);
                r.cast(&mut g, B, M, Some(Target::Object(x)));
                assert_eq!(count(&g, &g.battlefield, OP), 1)
            }
        }
        _ => (),
    }
}
pub(super) fn pick(g: &Game, row: &Value, m: &practice::Menu, s: &Selection) -> Option<usize> {
    let i = index(row);
    if i == 11894 {
        if let Some(k) = m
            .choices
            .iter()
            .position(|c| matches!(c.answer, Answer::Arrange(_, 1)))
        {
            return Some(k);
        }
    }
    if i == 11287 {
        if let Some(k) = m.choices.iter().position(|c| {
            matches!(&c.answer,Answer::Submit(Action::Cast{choices,..})if choices.x==2)
                || c.label == "2"
                || c.label == "X = 2"
        }) {
            return Some(k);
        }
    }
    if s.hand_menu.is_some() {
        let kick = matches!(
            i,
            11249 | 11482 | 11487 | 11582 | 11583 | 11714 | 11867 | 11875 | 11921 | 11957
        );
        if let Some(k)=m.choices.iter().position(|c|matches!(&c.answer,Answer::Submit(Action::Cast{choices,..})if !choices.face_down&&choices.alt.is_none()&&!choices.bestow&&choices.kicked==kick)){return Some(k)}
    }
    if matches!(i, 11321 | 11732 | 11964) {
        if let Some(k)=m.choices.iter().position(|c|matches!(c.answer,Answer::Toggle(id) if !s.cards.contains(&id)&&g.obj(id).controller==A&&g.obj(id).tapped)){return Some(k)}
    }
    let preferred = match i {
        11202 | 11279 | 11411 | 11432 | 11450 | 11515 | 11547 | 11554 | 11582 | 11730 | 11961
        | 11964 | 12014 => OP,
        11216 | 11250 | 11287 | 11429 | 11573 | 11645 | 11657 | 11749 | 11834 | 11853 | 11863
        | 11921 | 11987 => BE,
        11332 => "Swamp",
        11348 | 11454 => BA,
        11528 | 11782 | 12003 => CH,
        11691 => "Fecundity",
        11985 => "Gigantosaurus",
        _ => "",
    };
    for &id in &g.battlefield {
        if g.obj(id).card.name == preferred
            && (i != 11332 || g.obj(id).controller == B)
            && !s.new_targets.contains(&Target::Object(id))
            && !s.cards.contains(&id)
        {
            if let Some(k) = m
                .choices
                .iter()
                .position(|c| c.key == format!("card:{}", id.0 + 1))
            {
                return Some(k);
            }
        }
    }
    if matches!(i, 11716 | 11933) {
        if let Some(k) = m.choices.iter().position(|c| c.key == "player:2") {
            return Some(k);
        }
    }
    if s.cards.is_empty() || matches!(i, 11947 | 11904) {
        if let Some(k) = m.choices.iter().position(|c| {
            matches!(c.answer,Answer::Toggle(id) if !s.cards.contains(&id)) || c.key == "yes"
        }) {
            return Some(k);
        }
    }
    None
}
pub(super) fn resolved(game: &Game, row: &Value) {
    let i = index(row);
    let n = row["name"].as_str().unwrap();
    let mut copy = game.clone();
    let g = &mut copy;
    let r = &mut Run::new(i);
    r.settle(g);
    let x = source(g, row);
    let foe = Target::Player(B);
    let me = Target::Player(A);
    let obj = Target::Object;
    let ha = |g: &Game| hand(g, A);
    let hb = |g: &Game| hand(g, B);
    let hh = |g: &Game, p, n: &str| count(g, &g.player(p).hand, n);
    let body = |g: &Game, n: &str| count(g, &g.battlefield, n);
    let ex = |g: &Game, p, n: &str| count(g, &g.player(p).exile, n);
    let my = |g: &Game| life(g).0;
    let opp = |g: &Game| life(g).1;
    let before = ha(g);
    let other = |g: &mut Game, r: &mut Run| r.phase(g, B, Step::Main1);
    let after = |g: &mut Game, r: &mut Run| r.phase(g, A, Step::Main2);
    let end = |g: &mut Game, r: &mut Run| r.phase(g, A, Step::End);
    let combat = |g: &mut Game, r: &mut Run| r.phase(g, A, Step::BeginCombat);
    let swing = |g: &mut Game, r: &mut Run| {
        r.next(g);
        r.attack(g, A, &[x], foe)
    };
    let hit = |g: &mut Game, r: &mut Run| {
        swing(g, r);
        after(g, r)
    };
    let kill = |g: &mut Game, r: &mut Run, id| r.cast(g, B, M, Some(obj(id)));
    let shoot = |g: &mut Game, r: &mut Run, id| r.cast(g, B, SH, Some(obj(id)));
    let minus = |g: &Game, id| counter(g, id, CounterKind::M1M1);
    let host = |g: &Game| g.obj(x).attached_to.unwrap();
    let grounds = |g: &Game| {
        g.battlefield
            .iter()
            .filter(|&&id| g.obj(id).controller == A && g.obj(id).tapped)
            .count()
    };
    macro_rules! ally {
        () => {
            find(g, BE)
        };
    }
    macro_rules! enemy {
        () => {
            find(g, OP)
        };
    }
    macro_rules! cast {
        ($card:expr) => {
            r.cast(g, A, $card, None)
        };
        ($card:expr,$target:expr) => {
            r.cast(g, A, $card, Some($target))
        };
    }
    macro_rules! blocked {
        ($card:expr) => {{
            swing(g, r);
            block(g, r, x, &[find(g, $card)])
        }};
    }
    macro_rules! aim {
        ($id:expr) => {
            r.target = Some(obj($id))
        };
    }
    macro_rules! sac {
        ($id:expr) => {
            activate_card(g, r, A, $id)
        };
    }
    macro_rules! equip {
        ($id:expr) => {{
            let id = $id;
            use_ability(g, r, x, id);
            assert_eq!(host(g), id)
        }};
    }
    match i {
        11198 => {
            blocked!(OP);
            after(g, r);
            assert_eq!((grave(g, A, n), grave(g, B, OP)), (1, 1))
        }
        11199 => {
            swing(g, r);
            let h = hb(g);
            after(g, r);
            assert_eq!(hb(g), h - 1)
        }
        11202 => {
            assert_eq!(g.obj(enemy!()).controller, A);
            end(g, r);
            assert_eq!(ha(g), before)
        }
        11210 => {
            hit(g, r);
            assert_eq!(plus(g, x) + tokens(g, "Spirit") as i32, 1);
            assert_eq!(hh(g, A, n), 1)
        }
        11212 | 11377 => {
            r.cast(g, B, SH, Some(if i == 11212 { me } else { obj(x) }));
            assert_eq!(my(g), 40);
            assert!(g.battlefield.contains(&x));
            assert_eq!(g.obj(x).damage, 0);
            assert_eq!(grave(g, B, SH), 1)
        }
        11213 | 11526 => {
            assert_eq!(grave(g, A, BE), 0);
            assert_eq!(stat(g, ally!()), (if i == 11526 { 3 } else { 2 }, 2))
        }
        11214 | 11530 => {
            assert_eq!(body(g, OP), 1);
            assert_eq!(ex(g, B, OP), 0)
        }
        11216 => {
            assert_eq!(stat(g, ally!()), (6, 6));
            assert!(kw(g, ally!(), Keyword::Flying) && kw(g, ally!(), Keyword::FirstStrike));
            kill(g, r, ally!());
            assert_eq!(hh(g, A, n), 1)
        }
        11221 => {
            cast!(RA);
            assert_eq!(tokens(g, "Soldier"), 2);
            assert_eq!(my(g), 42)
        }
        11222 => {
            other(g, r);
            assert_eq!(
                grave(g, B, "Island") + grave(g, B, SH) + grave(g, B, M) + grave(g, B, DS),
                1
            );
            assert_eq!(hb(g), 4);
            assert_eq!(g.player(B).library.len(), 20)
        }
        11224 => {
            kill(g, r, x);
            assert_eq!(count(g, &g.player(A).library, n), 1);
            assert!(library(g, A) == n || g.obj(g.player(A).library[0]).card.name == n)
        }
        11226 => {
            sac!(find(g, "Pulsating Illusion"));
            assert_eq!(grave(g, A, ME), 1);
            assert_eq!(minus(g, enemy!()), 1)
        }
        11227 => {
            assert_eq!(life(g), (43, 37));
            assert_eq!((grave(g, B, OP), hb(g), ha(g)), (1, 2, 1));
            swing(g, r);
            assert_eq!(life(g), (46, 34))
        }
        11231 | 11654 => {
            r.next(g);
            aim!(ally!());
            r.attack(g, A, &[x, ally!(), find(g, ME)], foe);
            if i == 11231 {
                assert_eq!(plus(g, ally!()), 1)
            } else {
                assert_eq!(tokens(g, "Clue"), 1)
            }
        }
        11232 => {
            r.attack(g, A, &[x, ally!()], foe);
            assert_eq!(body(g, BE), 2);
            after(g, r);
            assert_eq!(hh(g, A, BE), 1);
            assert_eq!(opp(g), 32)
        }
        11233 => {
            let t = tok(g, "Food");
            sac!(t);
            assert_eq!(my(g), 43);
            assert_eq!(ha(g), 1);
            swing(g, r);
            assert_eq!(tokens(g, "Food"), 1)
        }
        11235 => {
            kill(g, r, x);
            assert_eq!(my(g), 43)
        }
        11236 | 11921 | 11694 => {
            let id = if i == 11921 { ally!() } else { x };
            aim!(enemy!());
            if i == 11921 {
                r.attack(g, A, &[id], foe)
            } else {
                swing(g, r)
            }
            r.until(g, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            let old = hb(g);
            assert!(g
                .submit(B, Action::DeclareBlockers { blocks: vec![] })
                .is_err());
            block(g, r, id, &[enemy!()]);
            if i == 11694 {
                assert_eq!(hb(g), old + 1)
            }
        }
        11238 => {
            swing(g, r);
            assert!(g.obj(find(g, BS)).tapped)
        }
        11239 => {
            swing(g, r);
            assert_eq!(my(g), 39);
            assert_eq!(tokens(g, "Clue"), 1);
            assert_eq!(g.player(A).pool.total(), 2)
        }
        11240 | 11763 => {
            assert_eq!(g.monarch(), Some(A));
            end(g, r);
            assert_eq!(ha(g), before + 1)
        }
        11243 => {
            hit(g, r);
            assert_eq!(grave(g, B, "Island"), 1)
        }
        11248 => {
            cast!("Skyknight Legionnaire");
            assert_eq!(stat(g, x), (4, 2));
            assert!(kw(g, x, Keyword::FirstStrike));
            other(g, r);
            assert_eq!(stat(g, x), (2, 1))
        }
        11249 => {
            assert_eq!(grave(g, A, ME), 1);
            assert_eq!(ha(g), 2)
        }
        11250 => {
            assert_eq!(stat(g, ally!()), (3, 3));
            r.attack(g, A, &[ally!()], foe);
            block(g, r, ally!(), &[enemy!()]);
            assert_eq!(stat(g, ally!()), (4, 4));
            other(g, r);
            assert_eq!(stat(g, ally!()), (3, 3))
        }
        11251 => {
            cast!(SH, foe);
            after(g, r);
            assert_eq!(g.player(A).pool.total(), 2)
        }
        11252 | 11254 | 11736 | 11767 => {
            cast!(ME);
            aim!(x);
            combat(g, r);
            match i {
                11252 => {
                    assert!(kw(g, x, Keyword::Menace));
                    assert_eq!(stat(g, x), (4, 3))
                }
                11254 => {
                    assert_eq!(host(g), find(g, ME));
                    assert_eq!(stat(g, host(g)), (3, 1))
                }
                11736 => assert_eq!(plus(g, x), 1),
                _ => assert_eq!(stat(g, x), (3, 2)),
            }
        }
        11258 => {
            sac!(tok(g, "Lander"));
            assert_eq!(opp(g), 38)
        }
        11265 => {
            assert_eq!(minus(g, x), 2);
            assert_eq!((ha(g), my(g)), (1, 39));
            swing(g, r);
            assert_eq!(minus(g, x), 4);
            assert_eq!(my(g), 38)
        }
        11271 => {
            kill(g, r, ally!());
            assert_eq!(plus(g, x), 1);
            assert_eq!(grave(g, A, ME), 1);
            shoot(g, r, x);
            assert_eq!(g.obj(x).damage, 2)
        }
        11279 => assert!(g.obj(enemy!()).tapped),
        11280 => {
            r.next(g);
            assert_eq!(body(g, BA), 1)
        }
        11282 | 11283 | 11489 => {
            swing(g, r);
            assert!(g.obj(x).tapped);
            r.next(g);
            assert!(!g.obj(x).tapped)
        }
        11284 => {
            blocked!("White Knight");
            after(g, r);
            assert_eq!(grave(g, A, n), 1);
            assert_eq!(stat(g, find(g, "White Knight")), (0, 2))
        }
        11285 => {
            hit(g, r);
            assert_eq!(stat(g, tok(g, "Sliver")), (1, 1))
        }
        11286 => {
            kill(g, r, x);
            assert_eq!(grave(g, A, n), 1);
            end(g, r);
            assert_eq!((hh(g, A, n), my(g)), (1, 39))
        }
        11287 => {
            assert_eq!(plus(g, x), 2);
            assert_eq!(plus(g, ally!()), 2)
        }
        11291 | 11303 => {
            if i == 11303 {
                r.attack(g, A, &[x], foe)
            }
            treasure(g, r);
            if i == 11291 {
                assert!(kw(g, x, Keyword::Flying))
            } else {
                assert_eq!(stat(g, x), (3, 2))
            }
        }
        11294 => {
            shoot(g, r, x);
            assert_eq!(ha(g), before + 1)
        }
        11295 => {
            combat(g, r);
            let id = find(g, BA);
            assert!(kw(g, id, Keyword::Trample) && kw(g, id, Keyword::Haste))
        }
        11299 | 11965 => {
            kill(g, r, x);
            if i == 11299 {
                aim!(enemy!())
            }
            let id = *g.player(A).graveyard.last().unwrap();
            sac!(id);
            assert_eq!(body(g, n), 1);
            if i == 11299 {
                assert_eq!(ex(g, B, OP), 1)
            } else {
                assert_eq!((my(g), ha(g)), (38, 2))
            }
            end(g, r);
            assert_eq!(ex(g, A, n), 1)
        }
        11302 => {
            swing(g, r);
            assert_eq!(stat(g, find(g, CH)), (3, 3))
        }
        11305 => {
            sac!(find(g, TERR));
            assert_eq!((plus(g, x), my(g)), (1, 41));
            swing(g, r);
            assert_eq!(body(g, BS) + body(g, TERR), 1)
        }
        11307 => {
            hit(g, r);
            assert_eq!(grave(g, A, n), 1)
        }
        11309 | 11360 => {
            assert_eq!(my(g), 45);
            if i == 11360 {
                assert_eq!(ex(g, A, HP), 1)
            } else {
                assert_eq!(grave(g, B, HP), 1)
            }
        }
        11312 => {
            cast!(SH, foe);
            assert_eq!(stat(g, x), (4, 3));
            other(g, r);
            assert_eq!(stat(g, x), (1, 3))
        }
        11313 => {
            r.next(g);
            r.attack(g, A, &[x, find(g, CH)], foe);
            assert_eq!(stat(g, x), (5, 3));
            assert!(kw(g, x, Keyword::Trample))
        }
        11314 => {
            kill(g, r, x);
            assert_eq!(
                (grave(g, A, BE), grave(g, B, OP), grave(g, A, n)),
                (1, 1, 1)
            );
            assert_eq!(controlled(g, A), 15)
        }
        11317 => {
            let id = enemy!();
            r.attack(g, B, &[id], me);
            block(g, r, id, &[x]);
            r.phase(g, B, Step::Main2);
            assert_eq!(grave(g, A, n), 1)
        }
        11320 => {
            kill(g, r, ally!());
            assert_eq!(hh(g, A, BE), 1);
            assert_eq!(grave(g, A, BE), 0)
        }
        11321 | 11732 | 11964 => {
            assert_eq!(grounds(g), 0);
            if i == 11964 {
                assert_eq!(g.obj(enemy!()).controller, A)
            }
        }
        11323 | 11324 | 11649 => {
            other(g, r);
            assert_eq!(
                opp(g),
                match i {
                    11323 => 38,
                    11324 => 42,
                    _ => 37,
                }
            )
        }
        11327 => assert_eq!(library(g, A), "Myr Enforcer"),
        11332 => {
            other(g, r);
            r.mana(g, host(g));
            assert_eq!(opp(g), 38)
        }
        11334 => {
            hit(g, r);
            assert_eq!(g.obj(g.player(B).library[0]).card.name, BA)
        }
        11335 => {
            cast!(ME);
            let id = tok(g, "Monk");
            assert_eq!(host(g), id);
            assert_eq!(stat(g, id), (2, 2));
            assert!(kw(g, id, Keyword::Trample) && kw(g, id, Keyword::Haste))
        }
        11340 => {
            r.next(g);
            assert_eq!(grave(g, A, "Plains"), 2);
            assert_eq!(tokens(g, "Insect"), 1)
        }
        11343 | 11593 | 11670 => {
            let mut seen = [false; 2];
            if i != 11593 {
                r.next(g)
            }
            for seed in 0..64 {
                let trial = &mut g.clone();
                trial.rng = mtg_engine::rng::Rng::new(seed);
                let won = if i == 11593 {
                    r.cast(trial, A, HP, None);
                    match (my(trial), hh(trial, A, HP), grave(trial, A, HP)) {
                        (50, 0, 1) => true,
                        (40, 1, 0) => false,
                        state => panic!("coin spell {state:?}"),
                    }
                } else {
                    r.attack(trial, A, &[x], foe);
                    if i == 11343 {
                        block(trial, r, x, &[enemy!()])
                    }
                    after(trial, r);
                    assert!(trial.battlefield.contains(&x));
                    if i == 11343 {
                        assert_eq!(body(trial, OP) + grave(trial, B, OP), 1);
                        grave(trial, B, OP) == 1
                    } else {
                        assert!(trial.obj(x).tapped);
                        match opp(trial) {
                            34 => true,
                            40 => false,
                            v => panic!("coin damage {v}"),
                        }
                    }
                };
                seen[won as usize] = true;
                if seen == [true; 2] {
                    break;
                }
            }
            assert_eq!(seen, [true; 2])
        }
        11344 => {
            sac!(find(g, MAP));
            assert_eq!(plus(g, x), 1);
            assert_eq!(g.player(A).pool.total(), 1)
        }
        11345 => {
            end(g, r);
            assert_eq!(my(g), 36);
            r.phase(g, B, Step::End);
            assert_eq!(opp(g), 36)
        }
        11346 => assert_eq!(grave(g, B, OP), 1),
        11348 => {
            assert_eq!(stat(g, host(g)).0, -1);
            shoot(g, r, host(g));
            assert_eq!(grave(g, B, BA), 1)
        }
        11352 => {
            cast!(RA);
            r.next(g);
            let t = tok(g, "Soldier");
            let h = ha(g);
            r.attack(g, A, &[t], foe);
            after(g, r);
            assert_eq!(ha(g), h + 1)
        }
        11353 => {
            r.next(g);
            r.attack(g, A, &[x, find(g, ME)], foe);
            after(g, r);
            assert_eq!(opp(g), 35)
        }
        11354 | 11707 | 12005 => {
            let id = find(g, FOREST);
            aim!(id);
            if i == 11354 {
                kill(g, r, x)
            } else if i == 11707 {
                cast!(SH, foe)
            }
            let land = *g
                .battlefield
                .iter()
                .find(|&&id| plus(g, id) == 3)
                .expect("animated land");
            assert!(kw(g, land, Keyword::Haste));
            assert_eq!(stat(g, land), (3, 3))
        }
        11356 => {
            let id = find(g, FOREST);
            aim!(id);
            kill(g, r, x);
            assert!(g.characteristics(id).types.has_subtype("Swamp"));
            assert_eq!(ex(g, A, n), 1)
        }
        11357 => {
            hit(g, r);
            assert_eq!(grave(g, A, "Plains"), 1)
        }
        11359 => {
            r.next(g);
            assert_eq!((my(g), ha(g), hb(g)), (42, 2, 3));
            assert_eq!(grave(g, A, n), 1)
        }
        11364 => {
            hit(g, r);
            assert_eq!(hb(g), 1);
            assert_eq!(grave(g, A, n), 1)
        }
        11366 => {
            assert_eq!(tokens(g, "Dragon"), 2);
            assert_eq!(ex(g, A, BE) + ex(g, A, ME), 2);
            r.cast(g, B, DS, Some(obj(x)));
            assert_eq!(tokens(g, "Dragon"), 0);
            assert_eq!(body(g, BE) + body(g, ME), 2)
        }
        11375 | 11695 => {
            cast!(RA);
            combat(g, r);
            assert_eq!(tokens(g, "Soldier"), 3);
            if i == 11375 {
                assert!(g
                    .battlefield
                    .iter()
                    .any(|&c| g.obj(c).token && kw(g, c, Keyword::Haste)));
                end(g, r);
                assert_eq!(tokens(g, "Soldier"), 2)
            } else {
                assert_eq!(plus(g, x), 3)
            }
        }
        11382 => {
            swing(g, r);
            assert_eq!(my(g), 45);
            assert_eq!(grave(g, A, "Plains"), 3);
            assert_eq!(ex(g, A, HP), 1)
        }
        11383 => {
            combat(g, r);
            let id = find(g, BS);
            assert_eq!(stat(g, id), (8, 8));
            assert!(g.characteristics(id).types.has_subtype("Robot"))
        }
        11384 => {
            assert_eq!((ha(g), my(g)), (2, 42));
            cast!(SH, foe);
            assert_eq!(hh(g, A, n), 1)
        }
        11390 => {
            assert_eq!(minus(g, x), 1);
            assert_eq!(hb(g), 2)
        }
        11391 => assert_eq!(ha(g), 2),
        11393 => {
            let id = g.player(A).graveyard[0];
            cast!("Zombify", obj(id));
            assert_eq!(host(g), ally!());
            assert_eq!(stat(g, ally!()), (3, 2));
            assert!(kw(g, ally!(), Keyword::Menace))
        }
        11397 => assert_eq!(plus(g, x), 1),
        11398 => {
            assert_eq!(host(g), tok(g, "Dwarf"));
            assert_eq!(stat(g, host(g)), (3, 4))
        }
        11399 => {
            land(g, r, A);
            assert_eq!(g.seat_markers(A).ring_bearer, Some(x))
        }
        11402 => {
            r.next(g);
            assert_eq!(grave(g, A, "Island"), 1);
            assert!(g.battlefield.contains(&x));
            assert_eq!(my(g), 40)
        }
        11408 => {
            kill(g, r, ally!());
            sac!(tok(g, "Clue"));
            assert_eq!(grave(g, A, "Plains"), 1);
            assert_eq!(ha(g), 1)
        }
        11411 => {
            assert_eq!(g.obj(enemy!()).controller, A);
            r.next(g);
            assert_eq!(opp(g), 39)
        }
        11414 => {
            swing(g, r);
            assert_eq!(body(g, ME), 1)
        }
        11416 => {
            kill(g, r, x);
            let id = g.player(B).graveyard[0];
            cast!("Cremate", obj(id));
            assert_eq!(hh(g, A, n), 1);
            assert_eq!(grave(g, A, ME), 1)
        }
        11420 | 11465 | 11542 | 11700 => {
            hit(g, r);
            assert_eq!(ha(g), before + 2)
        }
        11421 | 11739 => {
            let v = if i == 11421 { OP } else { "Serra Angel" };
            blocked!(v);
            assert_eq!(grave(g, B, v), 1)
        }
        11425 => {
            assert_eq!((my(g), ha(g)), (38, 1));
            r.next(g);
            assert_eq!((my(g), ha(g)), (36, 3))
        }
        11429 => {
            assert_eq!(ha(g), 1);
            kill(g, r, ally!());
            assert_eq!(ha(g), 2)
        }
        11432 => {
            assert_eq!(g.monarch(), Some(A));
            assert_eq!(g.obj(enemy!()).controller, A)
        }
        11433 => {
            swing(g, r);
            let id = find(g, WING);
            assert_eq!(stat(g, id), (-1, 2));
            assert!(!kw(g, id, Keyword::Flying));
            r.next(g);
            assert!(kw(g, id, Keyword::Flying))
        }
        11434 => {
            kill(g, r, ally!());
            end(g, r);
            assert_eq!(my(g), 41);
            assert_eq!(plus(g, find(g, ME)), 1)
        }
        11437 => {
            assert_eq!(g.seat.initiative, Some(A));
            end(g, r);
            let id = tok(g, "Faerie");
            assert!(kw(g, id, Keyword::Flying));
            assert_eq!(stat(g, id), (1, 1))
        }
        11439 | 11464 => {
            if i == 11464 {
                equip!(ally!())
            }
            r.attack(g, A, &[ally!()], foe);
            assert!(!g.obj(ally!()).tapped);
            let t = g.turn;
            r.attack(g, A, &[ally!()], foe);
            after(g, r);
            assert_eq!(g.turn, t);
            assert_eq!(opp(g), if i == 11439 { 33 } else { 32 })
        }
        11442 | 11475 => {
            sac!(tok(g, "Clue"));
            assert_eq!(ha(g), 1);
            if i == 11442 {
                assert_eq!(grave(g, B, "Island"), 3)
            } else {
                assert_eq!(plus(g, x), 1)
            }
        }
        11450 => {
            cast!(GROW, obj(enemy!()));
            assert_eq!(g.obj(host(g)).controller, A)
        }
        11454 => assert_eq!(grave(g, A, BA), 1),
        11457 => {
            combat(g, r);
            assert_eq!(my(g), 45);
            assert_eq!(grave(g, A, HP), 1)
        }
        11459 => {
            assert_eq!((grave(g, A, THINK), grave(g, A, DV)), (1, 1));
            flash(g, r);
            assert_eq!(ha(g), before + 2)
        }
        11467 => {
            assert_eq!(tokens(g, "Rhino"), 1);
            hit(g, r);
            assert_eq!(tokens(g, "Rhino"), 2);
            assert_eq!(opp(g), 34)
        }
        11469 | 11652 | 11741 | 11932 | 12039 => {
            let h = ha(g);
            sac!(find(g, TERR));
            match i {
                11469 => assert_eq!(stat(g, x), (3, 2)),
                11652 => assert_eq!((plus(g, x), plus(g, ally!())), (1, 1)),
                11741 => assert_eq!(plus(g, x), 1),
                11932 => assert_eq!(ha(g), h + 1),
                _ => assert_eq!((stat(g, x), stat(g, ally!())), ((4, 4), (3, 2))),
            }
        }
        11471 => {
            assert_eq!(opp(g), 39);
            other(g, r);
            assert_eq!(opp(g), 38)
        }
        11473 => {
            end(g, r);
            let id = tok(g, "Gremlin");
            assert_eq!(plus(g, id), 1);
            assert!(kw(g, id, Keyword::Trample))
        }
        11476 => {
            r.next(g);
            let id = tok(g, "Rebel");
            assert_eq!(host(g), id);
            r.attack(g, A, &[ally!(), id], foe);
            assert_eq!(ha(g), before + 2)
        }
        11478 => {
            let energy = |g: &Game| g.player_counter(A, &CounterKind::Named("ENERGY".into()));
            assert_eq!(energy(g), 1);
            swing(g, r);
            assert_eq!(energy(g), 2);
            r.next(g);
            assert_eq!((energy(g), my(g), ha(g)), (0, 39, 3))
        }
        11480 => {
            sac!(tok(g, "Blood"));
            assert_eq!(my(g), 41);
            assert_eq!(grave(g, A, ME), 1)
        }
        11482 => {
            assert_eq!(stat(g, ally!()), (3, 2));
            assert!(kw(g, x, Keyword::Haste));
            assert_eq!(stat(g, x), (2, 1))
        }
        11483 => {
            blocked!(OP);
            assert_eq!(g.obj(x).controller, B)
        }
        11485 => {
            let id = tok(g, "Army");
            assert_eq!(host(g), id);
            assert_eq!((stat(g, id), plus(g, id)), ((2, 1), 1));
            assert!(kw(g, id, Keyword::Menace))
        }
        11486 => {
            assert_eq!(stat(g, x), (5, 2));
            assert_eq!(stat(g, find(g, "Raging Goblin")), (4, 1));
            end(g, r);
            assert_eq!(grave(g, A, n) + grave(g, A, "Raging Goblin"), 2)
        }
        11487 => assert_eq!(grave(g, B, "Mana Confluence"), 1),
        11488 | 11759 => {
            if i == 11488 {
                r.phase(g, B, Step::End)
            }
            let role = if i == 11488 { "Goblin" } else { "Pirate" };
            let id = *g
                .battlefield
                .iter()
                .find(|&&id| {
                    g.obj(id).controller == B
                        && g.obj(id).token
                        && g.characteristics(id).types.has_subtype(role)
                })
                .expect("opponent token");
            assert_eq!(stat(g, id), (1, 1))
        }
        11492 => {
            kill(g, r, x);
            cast!("Raise Dead", obj(g.player(A).graveyard[0]));
            assert_eq!(hh(g, A, n), 1);
            assert_eq!(my(g), 42)
        }
        11493 => {
            swing(g, r);
            assert_eq!(grave(g, A, "Plains"), 1);
            assert_eq!(ha(g), 1)
        }
        11494 => {
            cast!(M, obj(enemy!()));
            assert_eq!(grave(g, B, OP), 1);
            end(g, r);
            assert_eq!(g.obj(enemy!()).controller, A);
            assert_eq!(plus(g, enemy!()), 1)
        }
        11495 => {
            let id = find(g, WING);
            r.attack(g, B, &[id], me);
            assert!(!kw(g, id, Keyword::Flying))
        }
        11725 => {
            let id = find(g, WING);
            let angel = find(g, "Serra Angel");
            let ground = enemy!();
            r.attack(g, B, &[id, angel, ground], me);
            assert_eq!(grave(g, B, WING), 1);
            assert_eq!(g.obj(angel).damage, 2);
            assert_eq!(g.obj(ground).damage, 0)
        }
        11497 => {
            end(g, r);
            assert_eq!(tokens(g, "Plant"), 1);
            assert_eq!(g.battlefield.iter().filter(|&&c| g.obj(c).token).count(), 2);
            shoot(g, r, tok(g, "Plant"));
            assert_eq!(plus(g, x), 1)
        }
        11499 => {
            assert_eq!(ha(g), 2);
            assert!(g
                .legal_actions_of_card(A, find_hand(g, A, "Raise Dead"))
                .iter()
                .all(|a| !matches!(a, Action::Cast { .. })))
        }
        11505 | 11506 | 11507 | 11508 => {
            aim!(find(g, WING));
            blocked!(if i == 11505 { BA } else { WING });
            assert!(!g.obj(x).tapped);
            assert!(!g
                .combat
                .as_ref()
                .unwrap()
                .attackers
                .iter()
                .any(|(id, _)| *id == x));
            if i == 11505 {
                assert!(g.obj(find(g, WING)).tapped)
            }
        }
        11513 => {
            swing(g, r);
            assert_eq!(g.obj(ally!()).damage, 1);
            assert!(g.obj(ally!()).tapped);
            assert_eq!(g.obj(x).damage, 2)
        }
        11514 => {
            let l = &g.player(B).library;
            assert_eq!(body(g, OP), 0);
            assert!(g.obj(l[l.len() - 2]).card.name == OP || g.obj(l[0]).card.name == OP)
        }
        11515 => {
            assert_eq!(ex(g, B, OP), 1);
            assert_eq!(host(g), find(g, ME));
            r.cast(g, B, DS, Some(obj(x)));
            assert_eq!(body(g, OP), 1)
        }
        11517 => {
            equip!(ally!());
            r.attack(g, A, &[ally!()], foe);
            assert_eq!(opp(g), 39);
            assert!(kw(g, ally!(), Keyword::Reach))
        }
        11519 => {
            r.attack(g, A, &[ally!()], foe);
            block(g, r, ally!(), &[find(g, WALL)]);
            after(g, r);
            assert_eq!((grave(g, A, BE), grave(g, B, WALL)), (1, 1))
        }
        11521 => {
            equip!(ally!());
            r.attack(g, A, &[ally!()], foe);
            block(g, r, ally!(), &[find(g, ME)]);
            assert!(kw(g, ally!(), Keyword::Deathtouch))
        }
        11522 => {
            swing(g, r);
            assert!(g.obj(enemy!()).tapped)
        }
        11523 | 11599 => {
            r.next(g);
            r.attack(g, A, &[x, ally!()], foe);
            assert!(kw(g, ally!(), Keyword::Flying));
            other(g, r);
            assert!(!kw(g, ally!(), Keyword::Flying))
        }
        11528 => {
            let id = find(g, CH);
            assert_eq!(host(g), id);
            assert!(kw(g, id, Keyword::Deathtouch) && kw(g, id, Keyword::FirstStrike))
        }
        11534 => {
            cast!(SH, obj(find(g, BA)));
            assert_eq!(grave(g, A, BA), 1)
        }
        11536 => {
            let id = find(g, BA);
            equip!(id);
            shoot(g, r, id);
            assert_eq!(grave(g, A, BA), 1)
        }
        11537 => {
            hit(g, r);
            assert_eq!(hh(g, A, "Plains"), 2)
        }
        11539 => {
            assert_eq!(ha(g), 1);
            assert!(kw(g, x, Keyword::Deathtouch))
        }
        11540 => assert_eq!(grave(g, B, OP), 1),
        11547 => {
            assert!(kw(g, enemy!(), Keyword::Menace));
            assert_eq!(stat(g, enemy!()), (4, 4))
        }
        11549 => {
            r.next(g);
            assert_eq!((ha(g), opp(g)), (2, 40))
        }
        11551 => {
            other(g, r);
            r.cast(g, B, ME, None);
            assert_eq!(stat(g, tok(g, "Insect")), (1, 1))
        }
        11554 => {
            r.phase(g, B, Step::End);
            assert_eq!(opp(g), 38)
        }
        11561 => {
            let old = controlled(g, A);
            swing(g, r);
            assert_eq!(
                controlled(g, A),
                old + 2,
                "B permanents {} B yard {:?}",
                controlled(g, B),
                g.player(B).graveyard
            );
            assert_eq!(controlled(g, B), 11)
        }
        11568 => {
            cast!(RA);
            let h = ha(g);
            kill(g, r, tok(g, "Soldier"));
            shoot(g, r, tok(g, "Soldier"));
            assert_eq!((ha(g), plus(g, x)), (h + 1, 1))
        }
        11573 => {
            assert_eq!(hh(g, A, BE), 1);
            assert_eq!(plus(g, x), 1)
        }
        11574 => {
            for id in [x, find(g, CH)] {
                assert!(g
                    .card_view(id)
                    .keywords
                    .iter()
                    .any(|kw| matches!(kw, Keyword::Protection(_) | Keyword::ProtectionFrom(..))))
            }
        }
        11578 | 11658 | 11718 => {
            let wall = if i == 11658 { "Giant Spider" } else { WALL };
            blocked!(wall);
            after(g, r);
            assert!(g.obj(find(g, wall)).tapped);
            other(g, r);
            assert!(g.obj(find(g, wall)).tapped)
        }
        11582 => {
            assert_eq!(g.obj(enemy!()).controller, A);
            assert!(kw(g, enemy!(), Keyword::Haste));
            other(g, r);
            assert_eq!(g.obj(enemy!()).controller, B)
        }
        11583 => {
            assert_eq!(tokens(g, "Soldier"), 2);
            assert!(kw(g, tok(g, "Soldier"), Keyword::Haste))
        }
        11585 => {
            aim!(enemy!());
            swing(g, r);
            r.next(g);
            assert_eq!(ex(g, B, OP), 1);
            assert_eq!(tokens(g, "Gold"), 1)
        }
        11586 | 11989 => {
            if i == 11989 {
                r.next(g);
                assert_eq!(grave(g, A, "Plains"), 1)
            }
            let h = ha(g);
            flash(g, r);
            assert_eq!(ha(g), h + 2)
        }
        11587 => {
            let id = find(g, "Getaway Car");
            sac!(id);
            r.attack(g, A, &[id], foe);
            assert!(kw(g, id, Keyword::FirstStrike))
        }
        11588 | 11842 | 11890 => {
            let wall = match i {
                11588 => WALL,
                11842 => BA,
                _ => "Serra Angel",
            };
            blocked!(wall);
            after(g, r);
            assert_eq!(grave(g, B, wall), 1)
        }

        11594 => {
            end(g, r);
            assert_eq!(my(g), 39);
            assert!(kw(g, x, Keyword::Haste))
        }
        11597 => {
            cast!(ME);
            end(g, r);
            assert_eq!(ha(g), 1)
        }
        11598 => {
            r.next(g);
            cast!(BS);
            r.attack(g, A, &[x], foe);
            assert_eq!(tokens(g, "Map"), 1);
            end(g, r);
            assert_eq!(body(g, "Thieving Magpie"), 1)
        }
        11603 => {
            cast!(HP);
            end(g, r);
            assert_eq!(plus(g, ally!()), 5)
        }
        11612 => {
            cast!(RA);
            cast!(BA);
            assert_eq!(tokens(g, "Soldier"), 3)
        }
        11616 => {
            kill(g, r, x);
            assert_eq!(minus(g, find(g, BA)), 2)
        }
        11625 => assert_eq!(hh(g, A, BS), 1),
        11629 => {
            assert_eq!(stat(g, x), (19, 19));
            assert_eq!(g.player(A).library.len(), 18);
            assert_eq!(grave(g, A, "Plains"), 0)
        }
        11637 => {
            aim!(enemy!());
            r.next(g);
            end(g, r);
            assert_eq!(g.obj(enemy!()).damage, 1)
        }
        11640 => {
            hit(g, r);
            assert_eq!(tokens(g, "Treasure"), 1)
        }
        11641 => {
            let old = by(g, ME, B);
            other(g, r);
            r.cast(g, B, ME, None);
            assert_eq!(ha(g), 0);
            r.cast(g, B, BS, None);
            assert_eq!(ha(g), 1);
            r.attack(g, B, &[old, enemy!()], me);
            assert_eq!(ha(g), 2)
        }
        11643 => {
            r.attack(g, A, &[ally!()], foe);
            assert_eq!(plus(g, ally!()), 1);
            kill(g, r, ally!());
            end(g, r);
            assert_eq!(stat(g, ally!()), (2, 2))
        }
        11645 => {
            r.attack(g, A, &[ally!(), find(g, ME)], foe);
            assert_eq!(stat(g, find(g, ME)), (2, 2))
        }
        11647 => {
            assert_eq!(plus(g, x), 2);
            assert_eq!(grounds(g), 3)
        }
        11653 => {
            kill(g, r, ally!());
            assert_eq!(tokens(g, "Food"), 1)
        }
        11657 => {
            assert_eq!((grave(g, A, BE), grave(g, B, OP)), (1, 1));
            assert_eq!(plus(g, x), 2)
        }
        11659 => {
            let t = grounds(g);
            assert!(t > 0);
            r.next(g);
            assert_eq!(grave(g, A, "Plains"), t)
        }
        11663 => {
            hit(g, r);
            assert_eq!(plus(g, x), 1);
            assert_eq!(tokens(g, "Food"), 1)
        }
        11664 => assert_eq!(grave(g, B, BS), 1),
        11665 => {
            r.next(g);
            assert_eq!(minus(g, ally!()), 1);
            assert_eq!(minus(g, enemy!()), 0)
        }
        11666 => {
            hit(g, r);
            assert!(g.seat.dungeons.contains_key(&A))
        }
        11669 => {
            assert_eq!(ha(g), 1);
            assert_eq!(stat(g, host(g)), (4, 4))
        }

        11673 => {
            let id = tok(g, "Army");
            assert_eq!(plus(g, id), 3);
            cast!(DV);
            assert_eq!(plus(g, id), 3);
            cast!(THINK);
            assert_eq!(plus(g, id), 6)
        }
        11675 => {
            let id = find_hand(g, A, "Fugitive Wizard");
            assert!(g.check_action(A, &Action::cast(id, vec![])).is_err());
            r.next(g);
            let h = ha(g);
            cast!("Fugitive Wizard");
            assert_eq!(ha(g), h)
        }
        11677 => {
            cast!(WING);
            assert_eq!(stat(g, x), (2, 2));
            other(g, r);
            assert_eq!(stat(g, x), (1, 1))
        }
        11680 => {
            kill(g, r, enemy!());
            sac!(tok(g, "Blood"));
            assert_eq!((plus(g, x), my(g)), (1, 41))
        }
        11688 => {
            other(g, r);
            r.cast(g, B, BS, None);
            assert_eq!(ha(g), 1)
        }
        11690 => {
            let id = tok(g, "Samurai");
            assert_eq!(stat(g, id), (3, 3));
            assert!(kw(g, id, Keyword::Vigilance));
            swing(g, r);
            assert_eq!(tokens(g, "Samurai"), 2)
        }
        11691 => {
            assert_eq!(hh(g, A, "Fecundity"), 1);
            let id = find(g, FOREST);
            assert_eq!(stat(g, id), (2, 2));
            assert!(kw(g, id, Keyword::FirstStrike))
        }
        11703 => {
            add(g, ally!(), CounterKind::P1P1);
            lead(g, r);
            assert_eq!(plus(g, ally!()), 2);
            r.next(g);
            r.attack(g, A, &[find(g, "Test Commander")], foe);
            assert_eq!(plus(g, ally!()), 3)
        }
        11708 => {
            assert_eq!(plus(g, x), 1);
            other(g, r);
            assert_eq!(plus(g, x), 2)
        }
        11712 => {
            land(g, r, A);
            let id = tok(g, "Elemental");
            assert_eq!(stat(g, id), (5, 5));
            kill(g, r, id);
            assert_eq!(opp(g), 37)
        }
        11714 => assert_eq!(grave(g, B, WING), 1),
        11716 => {
            assert_eq!(opp(g), 39);
            assert_eq!(plus(g, tok(g, "Army")), 1);
            other(g, r);
            assert_eq!(opp(g), 39);
            r.cast(g, B, DV, None);
            assert_eq!((opp(g), plus(g, tok(g, "Army"))), (37, 3))
        }
        11720 => {
            assert_eq!(g.player(A).pool.total(), 1);
            cast!(BA);
            assert_eq!(ha(g), before)
        }
        11722 => {
            assert!(kw(g, find(g, BS), Keyword::Hexproof));
            r.next(g);
            assert_eq!(ha(g), 2)
        }
        11730 => {
            assert_eq!(host(g), enemy!());
            r.next(g);
            assert_eq!(stat(g, tok(g, "Myr")), (1, 1));
            assert_eq!(grave(g, B, OP), 1, "corpse still on field {}", body(g, OP))
        }
        11731 => {
            cast!(BA);
            assert_eq!(plus(g, x), 1);
            kill(g, r, find(g, BA));
            assert_eq!(plus(g, x), 2)
        }
        11740 => {
            equip!(ally!());
            r.attack(g, A, &[ally!()], foe);
            assert_eq!(grave(g, A, "Plains"), 1);
            assert_eq!(ha(g), 0)
        }
        11742 => {
            assert_eq!(host(g), ally!());
            assert_eq!(stat(g, ally!()), (5, 3))
        }
        11746 => {
            other(g, r);
            assert_eq!(opp(g), 38)
        }
        11749 => {
            r.attack(g, A, &[ally!()], foe);
            block(g, r, ally!(), &[enemy!()]);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&c| g.obj(c).controller == B && g.obj(c).tapped)
                    .count(),
                12
            )
        }
        11750 => {
            assert_eq!(ha(g), 2);
            cast!(THINK);
            combat(g, r);
            assert_eq!(plus(g, ally!()), 1)
        }
        11751 | 11757 => {
            kill(g, r, ally!());
            assert_eq!(ex(g, A, BE), 1);
            if i == 11751 {
                end(g, r);
                assert_eq!(grave(g, A, n), 1)
            } else {
                r.next(g);
                assert_eq!(my(g), 38)
            }
            assert_eq!(ex(g, A, BE), 0);
            assert_eq!(body(g, BE), 1)
        }
        11762 => {
            let id = ally!();
            assert!(g.obj(id).moved_from.is_some());
            end(g, r);
            assert_ne!(ally!(), id)
        }
        11765 => {
            cast!(BS);
            assert!(g.obj(enemy!()).tapped);
            other(g, r);
            assert!(g.obj(enemy!()).tapped)
        }
        11768 => {
            end(g, r);
            assert_eq!(ha(g), 2)
        }
        11770 => {
            r.attack(g, A, &[x], foe);
            assert!(g.obj(ally!()).tapped);
            after(g, r);
            assert_eq!(opp(g), 31)
        }
        11772 => {
            assert!(kw(g, x, Keyword::Hexproof));
            other(g, r);
            assert!(!kw(g, x, Keyword::Hexproof))
        }
        11773 => {
            hit(g, r);
            assert_eq!(ex(g, B, "Island"), 10)
        }
        11774 => {
            assert_eq!(my(g), 37);
            kill(g, r, x);
            assert_eq!(my(g), 34)
        }
        11776 => {
            assert_eq!((g.player(A).exile.len(), g.player(B).exile.len()), (15, 12));
            assert_eq!(g.battlefield.len(), 1)
        }
        11778 => {
            assert_eq!(g.monarch(), Some(A));
            let id = *g
                .battlefield
                .iter()
                .find(|&&c| c != x && g.obj(c).controller == A && !g.obj(c).tapped)
                .unwrap();
            r.mana(g, id);
            assert_eq!(g.player(A).pool.total(), 2)
        }
        11782 => {
            assert_eq!(host(g), find(g, CH));
            assert_eq!(stat(g, host(g)), (4, 3))
        }
        11794 => {
            let id = tok(g, "Zombie");
            assert_eq!(stat(g, id), (2, 2));
            assert!(g.characteristics(id).types.has_subtype("Rogue"))
        }
        11803 => {
            land(g, r, A);
            land(g, r, A);
            assert_eq!(body(g, FOREST), 7);
            r.next(g);
            assert_eq!((ha(g), hb(g)), (2, 5))
        }
        11804 => {
            flash(g, r);
            assert_eq!(ha(g), 2);
            kill(g, r, x);
            assert_eq!(ha(g), 3);
            assert_eq!(minus(g, find(g, n)), 1)
        }
        11813 => {
            cast!(ME);
            assert_eq!(g.obj(g.player(A).library[0]).card.name, BS);
            cast!(BE);
            assert_eq!(ha(g), 1)
        }
        11818 => {
            r.next(g);
            assert!(g.obj(x).tapped);
            assert_eq!(my(g), 36)
        }
        11819 => {
            let act=g.legal_actions_of_card(A,find_hand(g,A,REAP)).into_iter().find(|a|matches!(a,Action::Cast{choices,..} if choices.sacrifice.contains(&ally!())||choices.cost_picks.iter().flatten().any(|&c|c==ally!()))).unwrap();
            submit(g, act);
            r.settle(g);
            assert_eq!(grave(g, B, OP), 1);
            assert_eq!(ha(g), 2)
        }
        11820 => {
            other(g, r);
            let id = find(g, FOREST);
            r.cast(g, B, "Stone Rain", Some(obj(id)));
            assert_eq!(body(g, FOREST), 5);
            assert_eq!(grave(g, A, FOREST), 0);
            assert!(!g.battlefield.contains(&id))
        }
        11824 => {
            assert_eq!(ex(g, A, BS) + ex(g, B, ANT), 2);
            r.cast(g, B, DS, Some(obj(find(g, BS))));
            kill(g, r, x);
            assert_eq!(hh(g, A, BS), 1)
        }
        11827 => {
            hit(g, r);
            assert_eq!(hh(g, A, BE), 1)
        }
        11832 => {
            swing(g, r);
            assert_eq!(stat(g, x), (5, 4));
            assert!(kw(g, x, Keyword::Trample));
            after(g, r);
            assert_eq!(hh(g, A, n), 1)
        }
        11834 => {
            assert_eq!(plus(g, ally!()), 1);
            assert!(
                kw(g, ally!(), Keyword::Hexproof)
                    && g.characteristics(ally!()).types.has_subtype("Crab")
            );
            other(g, r);
            assert!(!kw(g, ally!(), Keyword::Hexproof))
        }
        11839 => {
            r.attack(g, A, &[x, ally!(), find(g, ME)], foe);
            assert_eq!(opp(g), 39)
        }
        11840 => {
            r.next(g);
            assert_eq!(grave(g, A, n) + grave(g, A, BS) + grave(g, B, ANT), 3)
        }
        11847 => {
            hit(g, r);
            assert_eq!(opp(g), 40);
            assert_eq!(ha(g), 2);
            assert!(!g.obj(x).tapped)
        }
        11851 => {
            hit(g, r);
            assert_eq!(plus(g, x), 1)
        }
        11853 => {
            assert_eq!(stat(g, ally!()), (3, 4));
            assert!(!g.obj(ally!()).tapped && kw(g, ally!(), Keyword::Reach))
        }
        11855 => {
            assert_eq!(host(g), ally!());
            assert!(kw(g, ally!(), Keyword::Shroud));
            other(g, r);
            assert!(!kw(g, ally!(), Keyword::Shroud))
        }
        11856 => {
            cast!(GROW, obj(x));
            assert_eq!(stat(g, tok(g, "Wolf")), (2, 2))
        }
        11861 => {
            end(g, r);
            assert_eq!(grave(g, A, n), 1)
        }
        11863 => {
            assert_eq!(plus(g, ally!()), 1);
            r.attack(g, A, &[ally!()], foe);
            assert!(kw(g, ally!(), Keyword::Flying))
        }
        11865 => {
            r.cast(g, B, DS, Some(obj(find(g, BS))));
            assert!(g.obj(tok(g, "Powerstone")).tapped)
        }
        11867 => assert_eq!((hh(g, A, BE), hh(g, B, OP)), (1, 1)),
        11869 => {
            cast!(ME);
            assert_eq!(life(g), (41, 39));
            kill(g, r, find(g, ME));
            assert_eq!(life(g), (42, 38))
        }
        11873 => {
            r.attack(g, A, &[ally!()], foe);
            after(g, r);
            assert_eq!(plus(g, ally!()), 1);
            assert!(kw(g, ally!(), Keyword::Trample) && kw(g, ally!(), Keyword::Reach))
        }
        11875 => assert_eq!(ha(g), 3),
        11878 => {
            kill(g, r, ally!());
            assert_eq!(hh(g, A, BA), 1)
        }
        11881 => assert_eq!(ha(g), 1),
        11883 => {
            cast!(BA);
            assert_eq!(grave(g, A, BE), 1);
            assert_eq!(body(g, OP), 1)
        }
        11893 => {
            let id = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).controller == A && !g.obj(id).tapped && id != x)
                .unwrap();
            let name = g.obj(id).card.name.clone();
            r.mana(g, id);
            assert_eq!(hh(g, A, &name), 1)
        }
        11894 => {
            assert_eq!(library(g, A), "Plains");
            assert_eq!(
                count(g, &g.player(A).library[..2], ME) + count(g, &g.player(A).library[..2], BS),
                2
            )
        }
        11897 => {
            land(g, r, A);
            assert_eq!(stat(g, x), (5, 5));
            assert!(kw(g, x, Keyword::FirstStrike))
        }

        11900 => {
            swing(g, r);
            assert_eq!(my(g), 45);
            assert_eq!(grave(g, A, HP), 1)
        }
        11904 => {
            assert_eq!(plus(g, x), 3);
            assert_eq!(count(g, &g.player(A).library[..3], ME), 1);
            assert_eq!(body(g, ME), 0)
        }
        11905 => {
            equip!(ally!());
            assert_eq!(stat(g, ally!()), (7, 7));
            r.attack(g, A, &[ally!()], foe);
            block(g, r, ally!(), &[find(g, "Gigantosaurus")]);
            after(g, r);
            assert_eq!(ex(g, B, "Gigantosaurus"), 1)
        }
        11909 => {
            assert_eq!(ha(g), 1);
            assert_eq!(stat(g, x), (1, 4))
        }
        11910 => {
            other(g, r);
            assert_eq!(ex(g, A, BE), 1);
            let id = tok(g, BE);
            assert!(g.characteristics(id).types.has_subtype("Spirit"));
            r.phase(g, B, Step::End);
            assert_eq!(body(g, BE), 0)
        }
        11911 => {
            swing(g, r);
            assert_eq!(plus(g, x), 1);
            assert!(!g.obj(x).tapped)
        }
        11914 => {
            swing(g, r);
            assert_eq!(my(g), 39)
        }
        11923 => {
            aim!(enemy!());
            cast!(CH);
            assert!(g.obj(enemy!()).tapped)
        }
        11930 => {
            aim!(x);
            cast!("Bloodbraid Elf");
            assert_eq!(plus(g, x), 1)
        }
        11931 => {
            assert_eq!(plus(g, ally!()), 1);
            assert_eq!(stat(g, ally!()), (3, 3));
            assert!(g
                .characteristics(ally!())
                .types
                .has(mtg_engine::card::CardType::Artifact));
            assert_eq!(stat(g, enemy!()), (1, 1))
        }
        11933 => {
            assert_eq!(
                (grave(g, B, SH), grave(g, B, DV), grave(g, B, FOREST)),
                (1, 1, 1)
            );
            assert_eq!(plus(g, tok(g, "Army")), 2)
        }
        11934 => {
            assert_eq!(grave(g, A, ME), 1);
            assert_eq!(ha(g), 1);
            treasure(g, r);
            assert_eq!(opp(g), 39)
        }
        11935 => {
            assert!(g.is_creature(x));
            r.attack(g, A, &[x], foe);
            after(g, r);
            assert_eq!(ha(g), 1);
            other(g, r);
            assert!(!g.is_creature(x))
        }
        11936 => {
            blocked!(WALL);
            after(g, r);
            assert_eq!(g.obj(find(g, WALL)).controller, A);
            kill(g, r, x);
            assert_eq!(g.obj(find(g, WALL)).controller, B)
        }
        11939 => {
            r.attack(g, A, &[ally!()], foe);
            sac!(tok(g, "Clue"));
            assert!(g.seat.dungeons.contains_key(&A))
        }
        11942 => {
            r.attack(g, A, &[x], foe);
            assert_eq!(grave(g, B, OP), 1);
            assert_eq!(plus(g, x), 1)
        }
        11943 => {
            shoot(g, r, x);
            assert_eq!(opp(g), 37)
        }
        11945 => {
            assert_eq!(tokens(g, "Astartes"), 2);
            let id = tok(g, "Astartes");
            assert!(kw(g, id, Keyword::Vigilance));
            r.next(g);
            sac!(x);
            let soldier = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).token && !g.obj(id).tapped)
                .expect("uncrewed Warrior");
            r.attack(g, A, &[x, soldier], foe);
            assert!(kw(g, soldier, Keyword::Flying))
        }
        11946 => {
            r.attack(g, A, &[x], foe);
            assert!(g.obj(find(g, "Spark Elemental")).tapped);
            after(g, r);
            assert_eq!(opp(g), 36);
            end(g, r);
            assert_eq!(grave(g, A, "Spark Elemental"), 1)
        }
        11947 => {
            assert_eq!(
                (hh(g, A, "Shivan Dragon"), hh(g, A, "Thunderbreak Regent")),
                (1, 1)
            )
        }
        11948 => {
            r.next(g);
            r.attack(g, A, &[x, find(g, WING)], foe);
            assert_eq!(ha(g), 2)
        }
        11952 => {
            let c = body(g, "Plains");
            sac!(find(g, TERR));
            assert_eq!(body(g, "Plains"), c + 1);
            assert!(g
                .battlefield
                .iter()
                .any(|&id| g.obj(id).card.name == "Plains"
                    && g.obj(id).moved_from.is_some()
                    && !g.obj(id).tapped))
        }
        11955 => {
            land(g, r, A);
            sac!(tok(g, "Clue"));
            assert_eq!(plus(g, x), 1)
        }
        11956 => {
            let total = |g: &Game| tokens(g, "Clue") + tokens(g, "Treasure");
            assert_eq!(total(g), 3);
            hit(g, r);
            assert_eq!(total(g), 6)
        }
        11957 => assert_eq!(grave(g, B, ANT), 1),
        11958 => {
            aim!(enemy!());
            cast!(THINK);
            assert!(g.obj(enemy!()).tapped)
        }
        11959 | 11962 | 11981 => {
            if i == 11962 {
                assert_eq!(g.seat.initiative, Some(A))
            }
            equip!(ally!());
            r.attack(g, A, &[ally!()], foe);
            block(g, r, ally!(), &[enemy!()]);
            match i {
                11959 => assert_eq!(opp(g), 39),
                11962 => assert_eq!(grave(g, B, OP), 1),
                _ => {
                    after(g, r);
                    assert_eq!(ex(g, B, OP), 1);
                    assert_eq!(stat(g, tok(g, "Zombie")), (2, 2))
                }
            }
        }
        11961 | 12014 => {
            assert!(g.obj(enemy!()).tapped);
            if i == 11961 {
                assert_eq!(g.obj(enemy!()).controller, A)
            }
            r.next(g);
            assert!(g.obj(enemy!()).tapped)
        }
        11973 => {
            kill(g, r, ally!());
            sac!(tok(g, "Clue"));
            assert_eq!(stat(g, tok(g, "Soldier")), (1, 1))
        }
        11977 => {
            kill(g, r, x);
            assert_eq!(ex(g, A, n), 1);
            assert_eq!((hh(g, A, BE), hh(g, B, OP)), (1, 1))
        }
        11985 => assert_eq!(grave(g, B, "Gigantosaurus"), 1),
        11987 => {
            assert_eq!(grave(g, A, ME), 1);
            other(g, r);
            assert_eq!(ha(g), 1)
        }
        11991 => {
            swing(g, r);
            assert_eq!(grave(g, A, ME), 1);
            assert_eq!(ha(g), 2);
            assert_eq!(tokens(g, "Junk"), 1)
        }
        11992 => {
            hit(g, r);
            assert_eq!(ex(g, A, BE), 1)
        }
        11995 => {
            assert_eq!(g.seat.initiative, Some(A));
            blocked!(OP);
            assert_eq!(opp(g), 35)
        }
        11998 => {
            cast!(HP);
            assert_eq!(plus(g, x), 1)
        }
        12003 => assert_eq!(plus(g, find(g, CH)), 2),
        12006 => {
            other(g, r);
            assert_eq!(opp(g), 39)
        }
        12008 => {
            assert!(g.obj(x).tapped);
            after(g, r);
            assert_eq!(stat(g, x), (4, 4));
            assert_eq!(grave(g, A, FOREST), 0);
            assert_eq!(body(g, FOREST), 6)
        }
        12011 => {
            r.next(g);
            assert_eq!(grave(g, A, "Fugitive Wizard"), 1);
            assert_eq!(body(g, BA), 1)
        }
        12015 => assert_eq!(my(g), 42),
        12019 => {
            swing(g, r);
            assert_eq!(minus(g, x), 0);
            after(g, r);
            assert_eq!(minus(g, x), 1)
        }
        12020 => {
            assert!(g.obj(x).tapped);
            blocked!(OP);
            after(g, r);
            assert_eq!(ex(g, B, OP), 1);
            assert!(g.obj(tok(g, "Zombie")).tapped)
        }
        12022 => {
            hit(g, r);
            assert_eq!(my(g), 45);
            assert_eq!(grave(g, A, HP), 1)
        }
        12023 => {
            cast!(GROW, obj(enemy!()));
            assert_eq!(g.obj(enemy!()).controller, A);
            kill(g, r, x);
            assert_eq!(g.obj(enemy!()).controller, B)
        }
        12028 => {
            swing(g, r);
            assert_eq!(grave(g, A, "Plains"), 3);
            let t = grounds(g);
            kill(g, r, x);
            assert_eq!(grave(g, A, "Plains"), 0);
            assert_eq!(grounds(g), t - 1 + 3)
        }
        12032 => {
            let v = "Yoshimaru, Ever Faithful";
            kill(g, r, find(g, v));
            assert_eq!(hh(g, A, v), 1)
        }
        12035 => {
            let v = "Jace, Memory Adept";
            assert!(kw(g, ally!(), Keyword::Deathtouch));
            r.attack(g, A, &[ally!()], obj(find(g, v)));
            after(g, r);
            assert_eq!(grave(g, B, v), 1)
        }
        12036 => {
            swing(g, r);
            let id = find(g, BA);
            assert_eq!(g.obj(id).controller, A);
            assert!(g.obj(id).tapped);
            after(g, r);
            assert_eq!(opp(g), 32);
            end(g, r);
            assert_eq!(hh(g, B, BA), 1)
        }
        12037 => {
            aim!(ally!());
            r.next(g);
            r.attack(g, A, &[ally!(), x], foe);
            assert!(g.obj(ally!()).tapped);
            after(g, r);
            assert!(!g.obj(ally!()).tapped)
        }

        _ => panic!("missing case {i}"),
    }
}
