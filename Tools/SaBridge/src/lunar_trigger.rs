//! Trigger scripts drive normal engine actions. "setup" only adds fixture cards;
//! every scenario must reach priority and check an observable result.
use super::*;
use mtg_engine::decision::Purpose;
use mtg_engine::{card::CounterKind, scenario, Step, Zone};
fn ready(g: &Game) -> bool {
    matches!(g.pending(), Decision::Priority { .. })
        && g.stack.is_empty()
        && g.cast_window().is_none()
}
fn submit(g: &mut Game, a: Action) {
    let p = g.pending().player().unwrap();
    g.submit(p, a.clone())
        .unwrap_or_else(|e| panic!("{a:?}: {e:?}"));
}
#[derive(Default)]
struct Driver {
    target: Option<Target>,
    prefer: Option<String>,
    decline: bool,
    multi: bool,
}
impl Driver {
    fn until(&self, g: &mut Game, done: impl Fn(&Game) -> bool) {
        for _ in 0..180 {
            if done(g) {
                return;
            }
            let p = g.pending().player().unwrap();
            let a = match g.pending() {
                Decision::Priority { .. } => Action::Pass,
                Decision::DeclareAttackers { .. } | Decision::DeclareBlockers { .. } => {
                    scenario::default_answer(g).unwrap().1
                }
                Decision::PickOptions {
                    purpose: Purpose::Optional | Purpose::PayCost,
                    ..
                } => Action::yes(!self.decline),
                Decision::PickOptions {
                    purpose: Purpose::TriggerMode,
                    ..
                } => Action::PickOptions { picks: vec![0] },
                Decision::PickTargets {
                    mut options,
                    min,
                    max,
                    ..
                } => {
                    let aim = self.target.unwrap_or(Target::Player(B));
                    options.sort_by_key(|t| *t != aim);
                    options.truncate(if self.multi { max } else { min.max(1).min(max) });
                    Action::PickTargets { targets: options }
                }
                Decision::PickCards {
                    mut options, max, ..
                } => {
                    if let Some(n) = &self.prefer {
                        options.sort_by_key(|&id| g.obj(id).card.name != *n)
                    }
                    options.truncate(max);
                    Action::PickCards { cards: options }
                }
                Decision::Arrange { cards, .. } => Action::Arrange {
                    piles: vec![vec![], cards],
                },
                _ => practice::bot(g, p),
            };
            submit(g, a)
        }
        panic!("no progress {:?}", g.pending())
    }
    fn phase(&self, g: &mut Game, p: PlayerId, s: Step) {
        self.until(g, |g| ready(g) && g.active == p && g.step == s)
    }
    fn run(&self, g: &mut Game, a: Action) {
        submit(g, a);
        self.until(g, ready)
    }
}
fn player(s: &str) -> PlayerId {
    match s {
        "A" => A,
        "B" => B,
        _ => panic!("player {s}"),
    }
}
fn zone<'a>(g: &'a Game, z: &str) -> &'a [ObjectId] {
    let p = g.player(player(&z[..1]));
    match &z[1..] {
        "hand" => &p.hand,
        "grave" => &p.graveyard,
        "lib" => &p.library,
        "exile" => &p.exile,
        "field" => &g.battlefield,
        _ => panic!("zone {z}"),
    }
}
fn field(g: &Game, p: PlayerId, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).controller == p && g.obj(id).card.name == n)
        .unwrap_or_else(|| panic!("absent {n}"))
}
pub(super) fn check(mut g: Game, row: &Value) {
    let name = row["name"].as_str().unwrap();
    let mut run = Driver::default();
    let mut checks = 0;
    let mut started = false;
    for cmd in row["trigger"].as_array().unwrap() {
        let cmd = cmd.as_str().unwrap();
        let args: Vec<_> = cmd.split_whitespace().collect();
        let label = |s: &str| match s {
            "source" => name.to_owned(),
            "bear" => "Runeclaw Bear".into(),
            "baloth" => "Rumbling Baloth".into(),
            "drake" => "Wind Drake".into(),
            "ourDrake" => "Wind Drake".into(),
            "corpse" => "Walking Corpse".into(),
            "bot" | "enemybot" => "Memnite".into(),
            _ => s.replace('_', " "),
        };
        let id = |s: &str| {
            field(
                &g,
                if matches!(
                    s,
                    "baloth" | "drake" | "enemybot" | "Island" | "Wall_of_Wood"
                ) {
                    B
                } else {
                    A
                },
                &label(s),
            )
        };
        let target = |s: &str| match s {
            "A" | "B" => Target::Player(player(s)),
            "graveCreature" => Target::Object(g.player(A).graveyard[0]),
            _ => Target::Object(id(s)),
        };
        if let ["setup", z, n] = args.as_slice() {
            assert!(!started);
            let n = label(n);
            let mut db = mtg_engine::CardDb::from_texts([practice::printing(&n).script]);
            if n == "Raise the Alarm" {
                for spec in practice::token_specs() {
                    db.add_token_script(spec.key, spec.script);
                }
            }
            let def = db.get(&n).unwrap();
            g.create_card(
                player(&z[..1]),
                def,
                match &z[1..] {
                    "hand" => Zone::Hand,
                    "field" => Zone::Battlefield,
                    "grave" => Zone::Graveyard,
                    "lib" => Zone::Library,
                    "exile" => Zone::Exile,
                    _ => panic!("{cmd}"),
                },
            );
            g.refresh();
            continue;
        }
        started = true;
        match args.as_slice() {
            ["aim", s] => run.target = Some(target(s)),
            ["prefer", s] => run.prefer = Some(label(s)),
            ["multi"] => run.multi = true,
            ["decline"] => run.decline = true,
            ["respond"] => {
                submit(&mut g, Action::Pass);
                let c = *g
                    .player(B)
                    .hand
                    .iter()
                    .find(|&&c| g.obj(c).card.name == "Shock")
                    .unwrap();
                submit(&mut g, Action::cast(c, vec![Target::Player(A)]));
                if g.pending().player() == Some(B) {
                    submit(&mut g, Action::Pass)
                }
                assert_eq!(g.stack.len(), 1)
            }
            ["cast", p, n, targets @ ..] => {
                let who = player(p);
                let name = if *n == "exiledShock" {
                    "Shock".to_owned()
                } else {
                    label(n)
                };
                let p = g.player(who);
                let z = if *n == "exiledShock" {
                    &p.exile
                } else {
                    &p.hand
                };
                let c = *z
                    .iter()
                    .find(|&&c| g.obj(c).card.name == name)
                    .expect(&name);
                let a = if matches!(
                    targets.first(),
                    Some(&"morph" | &"kick" | &"bargain" | &"kicked")
                ) {
                    g.legal_actions_of_card(who,c).into_iter().find(|a|matches!(a,Action::Cast{choices,..} if match targets[0]{"morph"=>choices.face_down,"kick"=>choices.times==1,"kicked"=>choices.kicked,_=>!choices.optional_costs.is_empty()})).expect("cast option")
                } else {
                    Action::cast(c, targets.iter().map(|t| target(t)).collect())
                };
                if g.pending().player() != Some(who) {
                    submit(&mut g, Action::Pass)
                }
                run.run(&mut g, a);
            }
            ["activateX", s] => {
                let c = if *s == "hand" {
                    g.player(A).hand[0]
                } else {
                    id(s)
                };
                let mut a = g
                    .legal_actions_of_card(A, c)
                    .into_iter()
                    .find(|a| matches!(a, Action::Activate { .. }))
                    .unwrap();
                if let Action::Activate { choices, .. } = &mut a {
                    choices.x = 1
                }
                run.run(&mut g, a)
            }
            ["activate", s, ts @ ..] => {
                let c = if *s == "hand" {
                    g.player(A).hand[0]
                } else {
                    id(s)
                };
                let a=g.legal_actions_of_card(A,c).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if ts.iter().all(|s|choices.targets.iter().flatten().any(|t|*t==target(s))))).expect("activate");
                run.run(&mut g, a)
            }
            ["land", p, n] => {
                let p = player(p);
                let c = *g
                    .player(p)
                    .hand
                    .iter()
                    .find(|&&c| g.obj(c).card.name == label(n))
                    .expect(n);
                run.run(
                    &mut g,
                    Action::PlayLand {
                        card: c,
                        back: false,
                    },
                )
            }
            ["attack", p, ss @ ..] => {
                let p = player(p);
                let attackers = ss
                    .iter()
                    .map(|s| (id(s), Target::Player(if p == A { B } else { A })))
                    .collect();
                run.until(&mut g, |g| {
                    g.active == p && matches!(g.pending(), Decision::DeclareAttackers { .. })
                });
                run.run(&mut g, Action::DeclareAttackers { attackers })
            }
            ["block", s, t] => {
                let blocks = vec![(id(s), id(t))];
                run.until(&mut g, |g| {
                    matches!(g.pending(), Decision::DeclareBlockers { .. })
                });
                run.run(&mut g, Action::DeclareBlockers { blocks })
            }
            ["next"] => {
                run.phase(&mut g, B, Step::Main1);
                run.phase(&mut g, A, Step::Main1)
            }
            ["phase", p, s] => run.phase(
                &mut g,
                player(p),
                match *s {
                    "up" => Step::Upkeep,
                    "main" => Step::Main1,
                    "combat" => Step::BeginCombat,
                    "after" => Step::Main2,
                    "end" => Step::End,
                    _ => panic!("{s}"),
                },
            ),
            _ => {
                checks += 1;
                let value = |s: &str| s.parse::<i32>().unwrap();
                let pt = |c: ObjectId| {
                    let v = g.card_view(c);
                    (v.power.unwrap(), v.toughness.unwrap())
                };
                match args.as_slice() {
                    ["life", p, v] => assert_eq!(g.player(player(p)).life, value(v), "{cmd}"),
                    ["pool", v] => assert_eq!(g.player(A).pool.total() as i32, value(v), "{cmd}"),
                    ["faceDown", s] => assert!(g.is_face_down(id(s))),
                    ["monarch"] => assert_eq!(g.monarch(), Some(A)),
                    ["pt", s, a, b] => assert_eq!(pt(id(s)), (value(a), value(b)), "{cmd}"),
                    ["damage", s, v] => assert_eq!(g.obj(id(s)).damage, value(v), "{cmd}"),
                    ["counter", s, k, v] => assert_eq!(
                        g.obj(id(s))
                            .counters
                            .get(&CounterKind::parse(k))
                            .copied()
                            .unwrap_or(0),
                        value(v),
                        "{cmd}"
                    ),
                    ["keyword", s, k] => assert!(
                        g.card_view(id(s))
                            .keywords
                            .iter()
                            .any(|kw| format!("{kw:?}") == *k),
                        "{cmd}"
                    ),
                    ["tapped", s] => assert!(g.obj(id(s)).tapped, "{cmd}"),
                    ["goaded", s] => assert!(g.must_attack(id(s)), "{cmd}"),
                    ["top", s] => assert_eq!(
                        g.obj(*g.player(A).library.last().unwrap()).card.name,
                        label(s)
                    ),
                    ["dungeon"] => assert!(g.seat_markers(A).dungeon.is_some()),
                    ["playerCounter", p, k, v] => assert_eq!(
                        g.player(player(p))
                            .counters
                            .get(&CounterKind::parse(k))
                            .copied()
                            .unwrap_or(0),
                        value(v),
                        "{cmd}"
                    ),
                    ["noBlock", s, t] => {
                        assert!(g.cant_block(id(s)) || !g.can_block(id(s), id(t)), "{cmd}")
                    }
                    ["attached", s, t] => {
                        assert_eq!(g.obj(id(s)).attached_to, Some(id(t)), "{cmd}")
                    }
                    ["manifest", a, b] => {
                        let f = *g
                            .battlefield
                            .iter()
                            .find(|&&c| g.is_face_down(c))
                            .expect("manifest");
                        assert_eq!(pt(f), (value(a), value(b)));
                        assert_eq!(g.obj(id("source")).attached_to, Some(f))
                    }
                    ["token", p, n, v, stats @ ..] => {
                        let found: Vec<_> = g
                            .battlefield
                            .iter()
                            .copied()
                            .filter(|&c| {
                                g.obj(c).controller == player(p)
                                    && g.obj(c).token
                                    && (g.characteristics(c).types.has_subtype(n)
                                        || g.obj(c).card.name == label(n))
                            })
                            .collect();
                        assert_eq!(found.len() as i32, value(v), "{cmd}");
                        if let [a, b] = stats {
                            for c in found {
                                assert_eq!(pt(c), (value(a), value(b)), "{cmd}")
                            }
                        }
                    }
                    ["size", z, v] => assert_eq!(zone(&g, z).len() as i32, value(v), "{cmd}"),
                    ["count", z, n, v] => {
                        let ct = zone(&g, z)
                            .iter()
                            .filter(|&&c| {
                                (!z.ends_with("field") || g.obj(c).controller == player(&z[..1]))
                                    && g.obj(c).card.name == label(n)
                            })
                            .count();
                        assert_eq!(ct as i32, value(v), "{cmd}")
                    }
                    _ => panic!("unknown {cmd}"),
                }
            }
        }
    }
    assert!(ready(&g) && checks > 0)
}
