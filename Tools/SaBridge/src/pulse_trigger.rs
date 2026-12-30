//! Batch 199. Play forward from the client cast to exercise the actual event.
use super::*;
use mtg_engine::{card::CounterKind, scenario, Step};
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
            Decision::PickNumber { min, max, .. } if self.i == 11054 && min <= 3 && max >= 3 => {
                Action::PickNumber { n: 3 }
            }
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::TriggerMode,
                ..
            } => Action::PickOptions { picks: vec![0] },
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
            } => Action::yes(p == A && self.accept),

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

fn life(g: &Game) -> (i32, i32) {
    (g.player(A).life, g.player(B).life)
}
fn hand(g: &Game, p: PlayerId) -> usize {
    g.player(p).hand.len()
}
fn grave(g: &Game, p: PlayerId, n: &str) -> usize {
    count(g, &g.player(p).graveyard, n)
}
// Let the bot choose the source with follow-up spells reserved for the client.
// The Outlaw needs Shock in both paths before it enters. Resolve an early
// Terramorphic Expanse activation if the bot prioritizes fixing its mana.
pub(super) fn check(mut g: Game, row: &Value) {
    if index(row) != 11131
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
    if matches!(index(row), 11007 | 11011 | 11019 | 11092)
        && matches!(act,Action::Activate{source,..} if g.obj(source).card.name==TERR)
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
fn level(g: &Game, id: ObjectId) -> i32 {
    counter(g, id, CounterKind::Named("LEVEL".into()))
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
pub(super) fn prepare(g: &mut Game, row: &Value) {
    let i = index(row);
    match i {
        11131 => Run::new(i).cast(g, A, SH, Some(Target::Player(B))),
        _ => (),
    }
}
fn find_hand(g: &Game, p: PlayerId, n: &str) -> ObjectId {
    *g.player(p)
        .hand
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .unwrap()
}
pub(super) fn activate(mut g: Game, row: &Value, _: &mut Vec<Value>, _: &[Value]) {
    let i = index(row);
    let r = &mut Run::new(i);
    let n = row["name"].as_str().unwrap();
    match i {
        11012 | 11013 | 11052 | 11062 | 11064 | 11141 | 11070 | 11074 | 11086 | 11106 | 11131
        | 11132 | 11134 | 11137 | 11138 | 11139 | 11144 => {
            // Use the opposite side of each intervening condition or hand-size boundary.
            let mut fx = row["fixture"].clone();
            let seats = &mut fx["players"];
            match i {
                11012 => seats[0]["battlefield"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!(CH)),
                11013 => seats[1]["life"] = json!(10),
                11052 => seats[0]["graveyard"] = json!([BE, ME]),
                11062 => seats[0]["hand"] = json!([n, FOREST]),
                11064 | 11141 => seats[0]["battlefield"] = json!(vec!["Mountain"; 5]),
                11070 => seats[1]["battlefield"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!(BA)),
                11074 => seats[0]["battlefield"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!(ME)),
                11131 => (),
                _ => {
                    let size = match i {
                        11086 => 2,
                        11106 | 11132 | 11137 => 3,
                        11138 => 6,
                        _ => 4,
                    };
                    seats[1]["hand"] = json!(vec![ME; size])
                }
            }
            let mut alt = scenario::build(
                &mut practice::catalog_db(&[]),
                &serde_json::from_value(fx).unwrap(),
            )
            .unwrap();
            r.cast(&mut alt, A, n, None);
            let start = hand(&alt, A);
            match i {
                11012 | 11131 => assert_eq!(life(&alt), (40, 40)),
                11013 | 11074 => {
                    r.next(&mut alt);
                    assert_eq!(life(&alt).0, 40)
                }
                11052 => {
                    let id = source(&alt, row);
                    r.next(&mut alt);
                    r.attack(&mut alt, A, &[id], Target::Player(B));
                    assert_eq!(hand(&alt, A), start + 1)
                }
                11062 => {
                    land(&mut alt, r, A);
                    r.phase(&mut alt, A, Step::End);
                    assert_eq!(hand(&alt, A), start - 1)
                }
                11064 => assert_eq!(count(&alt, &alt.battlefield, BS), 1),
                11141 => assert_eq!(count(&alt, &alt.battlefield, OP), 1),
                11070 => {
                    r.next(&mut alt);
                    assert_eq!(hand(&alt, A), start + 1)
                }
                _ => {
                    r.phase(&mut alt, B, Step::Main1);
                    assert_eq!(life(&alt).1, 40)
                }
            }
        }
        11060 | 11105 => {
            // Destruction below the four-damage threshold must not trigger the Zubera.
            let mut fx = row["fixture"].clone();
            fx["players"][1]["hand"] = json!([M]);
            let mut alt = scenario::build(
                &mut practice::catalog_db(&[]),
                &serde_json::from_value(fx).unwrap(),
            )
            .unwrap();
            r.cast(&mut alt, A, n, None);
            let src = source(&alt, row);
            r.cast(&mut alt, B, M, Some(Target::Object(src)));
            assert_eq!(grave(&alt, A, n), 1);
            assert_eq!(hand(&alt, A), 0);
            assert_eq!(life(&alt), (40, 40))
        }
        11109 => {
            r.cast(&mut g, A, n, None);
            r.cast(&mut g, A, SH, Some(Target::Player(B)));
            r.phase(&mut g, A, Step::End);
            assert_eq!(life(&g).1, 38);
            assert_eq!(count(&g, &g.player(A).hand, "Plains"), 0)
        }
        11030 | 11087 => {
            // Controls only; neither test card is admitted to the playable catalog.
            let fixture = if i == 11030 {
                "Name:Test Leveler\nManaCost:W\nTypes:Creature Human\nPT:1/1\nK:Level up:W"
            } else {
                "Name:Test Vraska\nManaCost:2 B G\nTypes:Legendary Planeswalker Vraska\nLoyalty:5\n"
            };
            let mut db = practice::catalog_db(&[fixture]);
            let helper = if i == 11030 {
                "Test Leveler"
            } else {
                "Test Vraska"
            };
            let id = g.create_card(A, db.get(helper).unwrap(), mtg_engine::Zone::Battlefield);
            g.refresh();
            r.cast(&mut g, A, n, None);
            if i == 11030 {
                assert_eq!(level(&g, id), 2);
                assert_eq!(level(&g, find(&g, BE)), 0)
            } else {
                let src = source(&g, row);
                r.cast(&mut g, B, M, Some(Target::Object(src)));
                assert_eq!(life(&g).0, 43)
            }
        }
        11063 => {
            let mut fx = row["fixture"].clone();
            fx["players"]
                .as_array_mut()
                .unwrap()
                .push(json!({"life":40,"library":["Island","Island","Island"]}));
            let c = PlayerId(2);
            let mut multiplayer = scenario::build(
                &mut practice::catalog_db(&[]),
                &serde_json::from_value(fx).unwrap(),
            )
            .unwrap();
            r.cast(&mut multiplayer, A, n, None);
            let id = source(&multiplayer, row);
            r.next(&mut multiplayer);
            r.attack(&mut multiplayer, A, &[id], Target::Player(B));
            r.phase(&mut multiplayer, A, Step::Main2);
            assert_eq!(life(&multiplayer), (40, 32));
            assert_eq!(multiplayer.player(c).life, 32)
        }
        11048 => {
            let id = find(&g, BE);
            r.attack(&mut g, A, &[id], Target::Player(B));
            r.phase(&mut g, A, Step::Main2);
            r.cast(&mut g, A, n, None);
            assert_eq!(life(&g), (40, 38))
        }
        _ => (),
    }
}
pub(super) fn pick(g: &Game, row: &Value, m: &practice::Menu, s: &Selection) -> Option<usize> {
    let i = index(row);
    if i == 11028 {
        return m.choices.iter().position(|c|matches!(c.answer,Answer::Toggle(id)if !s.cards.contains(&id)&&g.obj(id).controller==A&&g.obj(id).tapped));
    }
    if matches!(i, 11090 | 11108 | 11129 | 11141) {
        let id = find(g, OP);
        if !s.new_targets.contains(&Target::Object(id)) && !s.cards.contains(&id) {
            return m
                .choices
                .iter()
                .position(|c| c.key == format!("card:{}", id.0 + 1));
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
    let x = source(g, row);
    let foe = Target::Player(B);
    let me = Target::Player(A);
    let obj = Target::Object;
    let ha = |g: &Game| hand(g, A);
    let hb = |g: &Game| hand(g, B);
    let hh = |g: &Game, p, n: &str| count(g, &g.player(p).hand, n);
    let body = |g: &Game, n: &str| count(g, &g.battlefield, n);
    let my = |g: &Game| life(g).0;
    let opp = |g: &Game| life(g).1;
    let before = ha(g);
    let other = |g: &mut Game, r: &mut Run| r.phase(g, B, Step::Main1);
    let after = |g: &mut Game, r: &mut Run| r.phase(g, A, Step::Main2);
    let end = |g: &mut Game, r: &mut Run| r.phase(g, A, Step::End);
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
    match i {
        10998 => {
            land(g, r, A);
            assert_eq!(hh(g, A, "Plains"), 1);
            other(g, r);
            let num = hb(g);
            land(g, r, B);
            assert_eq!(hb(g), num);
            assert_eq!(hh(g, B, "Island"), 2)
        }
        10999 => {
            for id in [x, ally!(), enemy!()] {
                assert_eq!(minus(g, id), 1)
            }
            assert_eq!(stat(g, x), (2, 2))
        }
        11000 | 11003 => {
            let mut ids = vec![ally!(), find(g, ME)];
            if i == 11003 {
                ids.push(find(g, "Fugitive Wizard"))
            }
            let mut lower = g.clone();
            r.attack(&mut lower, A, &ids[1..], foe);
            assert_eq!(ha(&lower), before);
            r.attack(g, A, &ids, foe);
            assert_eq!(ha(g), before + 1)
        }
        11001 => {
            other(g, r);
            let id = find(g, "Mountain");
            let mountain = *g
                .battlefield
                .iter()
                .find(|&&c| g.obj(c).controller == B && g.obj(c).card.name == "Mountain")
                .unwrap();
            assert_ne!(id, mountain);
            r.mana(g, mountain);
            assert_eq!(my(g), 41)
        }
        11002 => {
            swing(g, r);
            assert_eq!(opp(g), 39);
            after(g, r);
            assert_eq!(opp(g), 38)
        }
        11004 => {
            kill(g, r, ally!());
            assert_eq!(ha(g), before + 1)
        }
        11005 | 11054 => {
            let mut declined = g.clone();
            r.accept = false;
            kill(&mut declined, r, ally!());
            assert_eq!(my(&declined), 40);
            r.accept = true;
            kill(g, r, ally!());
            assert_eq!(my(g), if i == 11005 { 41 } else { 43 })
        }
        11006 => {
            r.next(g);
            for id in [x, ally!(), enemy!()] {
                assert_eq!(minus(g, id), 1)
            }
        }
        11007 | 11011 | 11092 => {
            activate_card(g, r, A, find(g, TERR));
            assert_eq!(grave(g, A, TERR), 1);
            assert_eq!(opp(g), if i == 11092 { 38 } else { 39 })
        }
        11008 | 11009 | 11010 | 11014 | 11023 => {
            let mut declined = g.clone();
            r.accept = false;
            for q in [&mut declined, &mut *g] {
                match i {
                    11008 => r.cast(q, A, SH, Some(foe)),
                    11009 => r.cast(q, A, HP, None),
                    11010 => r.cast(q, A, BE, None),
                    _ => r.cast(q, A, ME, None),
                }
                r.accept = true
            }
            assert_eq!(my(&declined), if i == 11009 { 45 } else { 40 });
            assert_eq!(my(g) - my(&declined), if i == 11023 { 3 } else { 1 })
        }
        11012 => assert_eq!(my(g), 38),
        11013 => {
            r.next(g);
            assert_eq!(my(g), 39)
        }
        11015 => {
            hit(g, r);
            assert_eq!(ha(g), before + 2);
            assert_eq!(opp(g), 37)
        }
        11016 | 11022 | 11036 => {
            shoot(g, r, x);
            assert_eq!(my(g), 38);
            assert_eq!(grave(g, A, n), 1)
        }
        11017 => {
            hit(g, r);
            assert_eq!(life(g), (43, 37))
        }
        11018 => {
            cast!(BA);
            assert_eq!(hh(g, A, "Plains"), 1)
        }
        11019 => {
            let lands = body(g, "Plains");
            activate_card(g, r, A, find(g, TERR));
            assert_eq!(body(g, "Plains"), lands + 1);
            assert!(g.battlefield.iter().any(|&c| g.obj(c).card.name == "Plains"
                && g.obj(c).moved_from.is_some()
                && !g.obj(c).tapped))
        }
        11020 => {
            other(g, r);
            activate_card(g, r, B, find(g, MAP));
            assert_eq!(grave(g, B, MAP), 1);
            assert_eq!(opp(g), 38)
        }
        11021 => {
            cast!("Unsummon", obj(ally!()));
            assert_eq!(hh(g, A, BE), 1);
            assert_eq!(hh(g, A, "Plains"), 1)
        }
        11024 => {
            cast!(BE);
            assert_eq!(my(g), 42)
        }
        11025 => {
            swing(g, r);
            assert_eq!(my(g), 40);
            after(g, r);
            assert_eq!(my(g), 42)
        }
        11026 => {
            r.attack(g, B, &[enemy!()], me);
            assert_eq!(ha(g), before + 1)
        }
        11027 | 11029 => {
            r.attack(g, A, &[ally!()], foe);
            after(g, r);
            assert_eq!(opp(g), 38);
            if i == 11027 {
                assert_eq!(my(g), 42)
            } else {
                assert_eq!(ha(g), before + 1)
            }
        }
        11028 => {
            let lands: Vec<_> = g
                .battlefield
                .iter()
                .filter(|&&id| g.obj(id).card.name == "Island" && g.obj(id).controller == A)
                .collect();
            assert_eq!(lands.len(), 7);
            assert!(lands.iter().all(|&&id| !g.obj(id).tapped))
        }
        11030 => {
            assert_eq!(level(g, x), 0);
            assert_eq!(level(g, ally!()), 0)
        }
        11031 => {
            other(g, r);
            assert_eq!(life(g), (40, 41));
            r.phase(g, A, Step::Main1);
            assert_eq!(life(g), (41, 41))
        }
        11032 | 11057 => {
            shoot(g, r, x);
            assert_eq!(life(g), (40, 38))
        }
        11033 => {
            other(g, r);
            r.cast(g, B, ME, None);
            assert_eq!(opp(g), 38)
        }
        11034 => {
            blocked!(OP);
            after(g, r);
            assert_eq!(my(g), 42)
        }
        11035 | 11040 | 11061 | 11124 => {
            let blocker = match i {
                11035 => "Vampire Nighthawk",
                11040 => "Colossal Dreadmaw",
                _ => BA,
            };
            blocked!(blocker);
            assert!(stat(g, find(g, blocker)).1 > stat(g, x).0);
            after(g, r);
            assert_eq!(grave(g, B, blocker), 1)
        }
        11037 => {
            shoot(g, r, x);
            assert_eq!(life(g), (40, 42))
        }
        11038 => {
            let mut bare = g.clone();
            kill(&mut bare, r, x);
            assert_eq!(ha(&bare), before);
            add(g, x, CounterKind::P1P1);
            kill(g, r, x);
            assert_eq!(ha(g), before + 1)
        }
        11039 => {
            cast!("Thraben Inspector");
            activate_card(g, r, A, tok(g, "Clue"));
            assert_eq!(my(g), 43);
            assert_eq!(hh(g, A, "Plains"), 1)
        }
        11041 => {
            shoot(g, r, x);
            assert_eq!(life(g), (38, 38))
        }
        11042 => {
            cast!(OP);
            assert_eq!(opp(g), 39)
        }
        11043 => {
            hit(g, r);
            assert_eq!(opp(g), 38);
            assert_eq!(ha(g), before + 3)
        }
        11044 => {
            cast!(BE);
            assert_eq!(opp(g), 38)
        }
        11045 => {
            cast!(SH, foe);
            assert_eq!(life(g), (42, 38))
        }
        11046 => {
            blocked!(OP);
            assert_eq!(g.obj(enemy!()).damage, 1);
            assert_eq!(g.obj(x).damage, 0)
        }
        11047 => {
            r.cast(g, B, SH, Some(me));
            assert_eq!(my(g), 38);
            assert_eq!(ha(g), before + 1)
        }
        11048 => assert_eq!(my(g), 36),
        11049 => {
            r.attack(g, B, &[enemy!(), find(g, ME)], me);
            assert_eq!(my(g), 42)
        }
        11050 => {
            kill(g, r, ally!());
            assert_eq!(count(g, &g.player(A).exile, BE), 1);
            assert_eq!(count(g, &g.player(B).exile, M), 1)
        }
        11051 => {
            r.attack(g, B, &[enemy!()], me);
            r.phase(g, B, Step::Main2);
            assert_eq!(my(g), 38);
            assert_eq!(hh(g, B, OP), 1)
        }
        11052 => {
            swing(g, r);
            assert_eq!(ha(g), before + 2)
        }
        11053 => {
            hit(g, r);
            assert_eq!(opp(g), 36);
            assert_eq!(stat(g, x), (2, 2))
        }
        11055 => {
            land(g, r, A);
            assert_eq!(hh(g, A, n), 1)
        }
        11056 => {
            kill(g, r, ally!());
            assert_eq!(life(g), (39, 40))
        }
        11058 => {
            shoot(g, r, ally!());
            assert_eq!(my(g), 38)
        }
        11059 => {
            other(g, r);
            r.cast(g, B, DV, None);
            assert_eq!(opp(g), 37)
        }
        11060 | 11105 => {
            other(g, r);
            r.cast(g, B, "Flame Slash", Some(obj(x)));
            assert_eq!(grave(g, A, n), 1);
            if i == 11060 {
                assert_eq!(ha(g), before + 3)
            } else {
                assert_eq!(opp(g), 37)
            }
        }
        11062 => {
            end(g, r);
            assert_eq!(ha(g), before + 1)
        }
        11063 => {
            hit(g, r);
            assert_eq!(life(g), (40, 32))
        }
        11064 => assert_eq!(grave(g, B, BS), 1),
        11065 => {
            assert_eq!(stat(g, ally!()), (1, 1));
            assert_eq!(stat(g, x), (3, 3));
            other(g, r);
            assert_eq!(stat(g, ally!()), (2, 2))
        }
        11066 => {
            other(g, r);
            land(g, r, B);
            assert_eq!(plus(g, x), 1)
        }
        11067 => {
            let old = body(g, FOREST);
            other(g, r);
            land(g, r, B);
            assert_eq!(hh(g, A, FOREST), 0);
            assert_eq!(body(g, FOREST), old + 2)
        }
        11068 => {
            blocked!("Phyrexian Hulk");
            assert_eq!(grave(g, B, "Phyrexian Hulk"), 1)
        }
        11069 => {
            hit(g, r);
            assert_eq!(grave(g, B, "Island"), 2)
        }
        11070 => {
            r.next(g);
            assert_eq!(ha(g), before + 2)
        }
        11071 => assert_eq!(my(g), 45),
        11072 => {
            r.target = Some(obj(ally!()));
            r.attack(g, A, &[ally!()], foe);
            assert_eq!(stat(g, ally!()), (4, 2));
            after(g, r);
            assert_eq!(opp(g), 36)
        }
        11073 => {
            assert_eq!(plus(g, ally!()), 1);
            assert_eq!(plus(g, find(g, ME)), 1);
            assert_eq!(plus(g, x), 0)
        }
        11074 => {
            r.next(g);
            assert_eq!(my(g), 41)
        }
        11075 => {
            swing(g, r);
            assert_eq!(g.player(B).exile.len(), 2)
        }
        11076 => {
            hit(g, r);
            assert_eq!(life(g), (36, 36))
        }
        11077 => {
            end(g, r);
            assert_eq!(ha(g), before + 1);
            assert_eq!(minus(g, x) + minus(g, find(g, BA)), 1)
        }
        11078 => {
            r.next(g);
            assert_eq!(grave(g, A, BE), 1);
            assert_eq!(grave(g, B, OP), 1)
        }
        11079 | 11080 | 11082 | 11083 => {
            let id = ally!();
            std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
            g.refresh();
            r.target = Some(obj(id));
            let mut declined = g.clone();
            r.accept = false;
            for q in [&mut declined, &mut *g] {
                match i {
                    11079 => r.cast(q, A, BE, None),
                    11080 => r.cast(q, A, SH, Some(foe)),
                    11082 => r.cast(q, A, THINK, None),
                    _ => r.cast(q, A, HP, None),
                }
                r.accept = true
            }
            assert!(declined.obj(id).tapped);
            assert!(!g.obj(id).tapped)
        }
        11081 => {
            let size = g.battlefield.len();
            cast!(SH, foe);
            assert_eq!(g.battlefield.len(), size - 1);
            assert_eq!(ha(g), before)
        }
        11084 => {
            blocked!(OP);
            assert_eq!(stat(g, x), (4, 4));
            other(g, r);
            assert_eq!(stat(g, x), (2, 2))
        }
        11085 | 11102 | 11103 | 11130 => {
            let id = find_hand(g, A, REAP);
            let victim = ally!();
            let act=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Cast{choices,..}if choices.sacrifice.contains(&victim)||choices.cost_picks.iter().flatten().any(|&u|u==victim))).expect("sacrifice the Bear");
            submit(g, act);
            r.settle(g);
            assert_eq!(grave(g, A, BE), 1);
            assert_eq!(plus(g, x), 1);
            assert_eq!(hh(g, A, "Plains"), 2)
        }
        11086 | 11106 | 11132 | 11137 | 11138 | 11139 => {
            other(g, r);
            assert_eq!(
                opp(g),
                match i {
                    11086 | 11106 => 37,
                    11138 => 36,
                    _ => 38,
                }
            )
        }
        11087 => {
            kill(g, r, x);
            assert_eq!(my(g), 40)
        }
        11088 => {
            r.next(g);
            r.attack(g, A, &[x, ally!(), find(g, ME)], foe);
            assert_eq!(stat(g, x), (3, 3))
        }
        11089 => {
            blocked!(BA);
            assert_eq!(grave(g, B, BA), 1)
        }
        11090 => assert_eq!(opp(g), 38),
        11091 => {
            blocked!(OP);
            assert_eq!(life(g), (42, 38))
        }
        11093 => {
            cast!(CH);
            assert_eq!(hh(g, A, "Plains"), 1);
            cast!(CH);
            assert_eq!(hh(g, A, "Plains"), 1)
        }
        11094 => {
            cast!(CH);
            assert_eq!(my(g), 42)
        }
        11095 => {
            cast!(THINK);
            assert_eq!(grave(g, B, "Island"), 2)
        }
        11096 | 11113 => {
            blocked!(OP);
            assert!(!g.obj(x).tapped);
            after(g, r);
            assert_eq!(g.obj(x).damage, 0);
            assert_eq!(g.obj(enemy!()).damage, 0)
        }
        11097 => {
            r.cast(g, B, SH, Some(me));
            assert_eq!(life(g), (38, 35))
        }
        11098 => {
            swing(g, r);
            assert_eq!(grave(g, B, "Swamp"), 11);
            assert_eq!(g.player(B).library.len(), 10)
        }
        11099 => {
            r.next(g);
            assert_eq!(ha(g), before + 2)
        }
        11100 => {
            other(g, r);
            assert_eq!(hh(g, B, OP), 1)
        }
        11101 => {
            other(g, r);
            assert_eq!(grave(g, B, OP), 1)
        }
        11104 => {
            other(g, r);
            assert_eq!(g.player(B).graveyard.len(), 1)
        }
        11107 => {
            cast!(GROW, obj(x));
            assert_eq!(stat(g, x), (4, 6));
            other(g, r);
            assert_eq!(stat(g, x), (1, 1))
        }
        11108 => {
            assert!(g.obj(enemy!()).tapped);
            assert_eq!(my(g), 42)
        }
        11109 => {
            cast!(SH, foe);
            cast!(SH, foe);
            end(g, r);
            assert_eq!(hh(g, A, "Plains"), 1)
        }
        11110 => {
            hit(g, r);
            assert_eq!(grave(g, B, "Island"), 2)
        }
        11111 => {
            swing(g, r);
            assert!(g.obj(enemy!()).tapped)
        }
        11112 => {
            blocked!("Phyrexian Hulk");
            assert_eq!(stat(g, x), (5, 5))
        }
        11114 | 11125 => {
            other(g, r);
            r.cast(g, B, ME, None);
            assert_eq!(grave(g, B, OP), 1);
            assert_eq!(body(g, ME), 1)
        }
        11115 => {
            hit(g, r);
            assert_eq!(ha(g), before + 3);
            assert_eq!(hh(g, B, "Island"), 3)
        }
        11116 => {
            hit(g, r);
            assert_eq!(ha(g), before + 2);
            assert_eq!(life(g), (39, 39))
        }
        11117 => {
            swing(g, r);
            assert_eq!(g.obj(enemy!()).damage, 1);
            assert_eq!(g.obj(find(g, WING)).damage, 0)
        }
        11118 => {
            cast!("Watchwolf");
            assert_eq!(opp(g), 38)
        }
        11119 => {
            hit(g, r);
            assert_eq!(opp(g), 38);
            r.next(g);
            assert_eq!(opp(g), 37)
        }
        11120 => assert_eq!(my(g), 44),
        11121 => {
            blocked!("Wall of Stone");
            r.phase(g, A, Step::EndCombat);
            assert_eq!(
                counter(
                    g,
                    find(g, "Wall of Stone"),
                    CounterKind::Named("M0M2".into())
                ),
                1
            )
        }
        11122 => {
            r.attack(g, A, &[ally!()], foe);
            assert!(g.obj(ally!()).tapped);
            r.attack(g, B, &[enemy!()], me);
            assert!(!g.obj(ally!()).tapped)
        }
        11123 => {
            land(g, r, A);
            assert_eq!(stat(g, x), (3, 3));
            other(g, r);
            assert_eq!(stat(g, x), (2, 2))
        }
        11126 => {
            blocked!(OP);
            assert_eq!(minus(g, enemy!()), 1);
            assert_eq!(stat(g, enemy!()), (1, 1))
        }
        11127 => {
            swing(g, r);
            block(g, r, x, &[enemy!(), find(g, ME)]);
            assert_eq!(stat(g, x), (4, 4))
        }
        11128 => {
            end(g, r);
            assert_eq!(my(g), 40);
            r.phase(g, B, Step::End);
            assert_eq!(opp(g), 38)
        }
        11129 | 11141 => assert_eq!(hh(g, B, OP), 1),
        11131 => assert_eq!(life(g), (42, 36)),
        11133 => {
            other(g, r);
            assert_eq!(grave(g, B, "Island"), 4)
        }
        11134 | 11144 => {
            other(g, r);
            assert_eq!(opp(g), 37)
        }
        11135 => {
            other(g, r);
            r.cast(g, B, BS, None);
            assert_eq!(ha(g), before + 1);
            r.cast(g, B, BS, None);
            assert_eq!(ha(g), before + 1)
        }
        11136 => {
            r.next(g);
            assert_eq!(minus(g, x), 2);
            assert_eq!(my(g), 40)
        }
        11140 => {
            assert_eq!(grave(g, B, OP), 1);
            assert_eq!(g.obj(find(g, CH)).damage, 0);
            assert_eq!(g.obj(x).damage, 0)
        }
        11142 => {
            assert_eq!(count(g, &g.player(A).exile, BA), 1);
            assert_eq!(my(g), 44)
        }
        11143 => {
            let num = hb(g) as i32 - 1;
            kill(g, r, ally!());
            assert_eq!(opp(g), 40 - num)
        }
        11145 => {
            swing(g, r);
            assert_eq!(stat(g, x), (6, 5));
            assert_eq!(stat(g, ally!()), (4, 4))
        }
        11146 => {
            swing(g, r);
            after(g, r);
            assert_eq!(body(g, BA), 1);
            assert_eq!(hh(g, A, BA), 0)
        }
        11147 => {
            cast!(BE);
            assert_eq!(stat(g, x), (3, 3));
            other(g, r);
            assert_eq!(stat(g, x), (1, 1))
        }
        11148 => {
            let id = find(g, "Jace, Memory Adept");
            let loyalty = counter(g, id, CounterKind::loyalty());
            end(g, r);
            assert_eq!(plus(g, ally!()), 1);
            assert_eq!(counter(g, id, CounterKind::loyalty()), loyalty + 1)
        }
        11149 => {
            cast!(SH, obj(ally!()));
            assert_eq!(hh(g, A, BE), 1);
            assert_eq!(grave(g, A, SH), 1)
        }
        11150 => {
            let untapped = g
                .battlefield
                .iter()
                .filter(|&&c| g.obj(c).controller == A && c != x && !g.obj(c).tapped)
                .count();
            assert_eq!(untapped, 12);
            end(g, r);
            assert_eq!(my(g), 40 - untapped as i32)
        }
        11151 => {
            cast!(SH, obj(ally!()));
            assert_eq!(stat(g, ally!()), (5, 5));
            assert_eq!(g.obj(ally!()).damage, 2)
        }
        11152 => {
            let id = ally!();
            r.attack(g, A, &[id], foe);
            block(g, r, id, &[enemy!(), find(g, ME)]);
            assert_eq!(stat(g, id), (8, 8))
        }

        _ => panic!("unexpected trigger index {i}"),
    }
}
