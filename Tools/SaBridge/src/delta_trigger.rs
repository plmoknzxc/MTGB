//! Trigger cases: a legal AI cast followed by combat, spell or ability events.
//! The human cast starts separately from the identical pre-event state.
use super::*;
use mtg_engine::{
    card::{CounterKind, Keyword},
    scenario, Step,
};
const BE: &str = "Runeclaw Bear";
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
            Decision::Arrange { cards, .. } if matches!(self.i, 8881 | 8934) => Action::Arrange {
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
                let wanted = if self.i == 8890 { "Pacifism" } else { "Plains" };
                options.sort_by_key(|&x| g.obj(x).card.name != wanted);
                options.truncate(max);
                Action::PickCards { cards: options }
            }
            Decision::PickTargets { options, max, .. } => Action::PickTargets {
                targets: options.into_iter().take(max).collect(),
            },
            Decision::PickOptions {
                purpose:
                    mtg_engine::decision::Purpose::TriggerMode | mtg_engine::decision::Purpose::Vote,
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
fn life(g: &Game) -> (i32, i32) {
    (g.player(A).life, g.player(B).life)
}
fn hand(g: &Game, p: PlayerId) -> usize {
    g.player(p).hand.len()
}
fn grave(g: &Game, p: PlayerId, n: &str) -> usize {
    count(g, &g.player(p).graveyard, n)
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
fn idx(r: &Value) -> usize {
    index(r) as usize
}
fn name(r: &Value) -> &str {
    r["name"].as_str().unwrap()
}
pub(super) fn check(mut g: Game, r: &Value) {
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
        Run::new(index(r)).settle(&mut g);
        ai = practice::bot(&g, A);
    }
    assert!(
        matches!(ai,Action::Cast{card,..}|Action::PlayLand{card,..} if card==src),
        "AI {} {ai:?}",
        name(r)
    );
    submit(&mut g, ai);
    for _ in 0..120 {
        if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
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

pub(super) fn prepare(_: &mut Game, _: &Value) {}
pub(super) fn activate(_: Game, _: &Value, _: &mut Vec<Value>, _: &[Value]) {}
pub(super) fn pick(g: &Game, r: &Value, m: &practice::Menu, sel: &Selection) -> Option<usize> {
    if idx(r) == 8913 || idx(r) == 8886 {
        let id = find(g, BA);
        if !sel.new_targets.contains(&Target::Object(id)) && !sel.cards.contains(&id) {
            if let Some(k) = m
                .choices
                .iter()
                .position(|c| c.key == format!("card:{}", id.0 + 1))
            {
                return Some(k);
            }
        }
    }
    if idx(r) == 8941 {
        return m
            .choices
            .iter()
            .position(|c| c.label == "2" || c.label == "X = 2");
    }
    None
}
pub(super) fn resolved(game: &Game, row: &Value) {
    let i = index(row);
    let n = name(row);
    let mut h = game.clone();
    let g = &mut h;
    let mut z = Run::new(i);
    let r = &mut z;
    let x = find(g, n);
    let obj = Target::Object;
    let foe = Target::Player(B);
    let ally = || row["ally"].as_str().unwrap();
    let enemy = || row["enemy"].as_str().unwrap();
    let token_count = |g: &Game| {
        g.battlefield
            .iter()
            .filter(|&&c| g.obj(c).token && g.obj(c).controller == A)
            .count()
    };
    let before = hand(g, A);
    let kill = |g: &mut Game, r: &mut Run, t| r.cast(g, A, "Murder", Some(obj(t)));
    let top = |g: &Game| g.player(A).library.len();
    let atk = |g: &mut Game, r: &mut Run, t| r.attack(g, A, &[t], foe);
    let after = |g: &mut Game, r: &mut Run| r.phase(g, A, Step::Main2);
    let turn = |g: &mut Game, r: &mut Run| r.next(g);
    let upkeep = |g: &mut Game, r: &mut Run| {
        r.phase(g, B, Step::Main1);
        r.phase(g, A, Step::Upkeep)
    };
    let finish = |g: &mut Game, r: &mut Run| r.phase(g, A, Step::End);
    let body = |g: &Game| stat(g, x);
    let bump = |g: &Game, c| stat(g, c).0;
    match i {
        8859 => {
            r.cast(g, B, "Shock", Some(obj(find(g, BE))));
            assert_eq!(hand(g, A), 1)
        }
        8860 => {
            r.cast(g, A, "Coiling Oracle", None);
            assert_eq!(body(g), (5, 3))
        }
        8861 => {
            r.phase(g, A, Step::BeginCombat);
            assert_eq!(stat(g, find(g, BA)), (6, 6))
        }
        8862 | 8897 => {
            turn(g, r);
            use_ability(g, r, x, find(g, BE));
            let l = top(g);
            atk(g, r, x);
            after(g, r);
            assert_eq!(top(g) + 1, l);
            if i == 8862 {
                assert_eq!(hand(g, A), 2)
            } else {
                assert!(g
                    .battlefield
                    .iter()
                    .any(|&id| g.obj(id).card.name == "Plains" && g.obj(id).tapped))
            }
        }
        8863 | 8865 | 8882 | 8908 | 8916 | 8947 => {
            r.target = Some(foe);
            kill(g, r, x);
            match i {
                8863 | 8908 => assert_eq!(life(g).0, 42),
                8865 => {
                    assert_eq!(life(g).0, 42);
                    assert_eq!(hand(g, A), 2)
                }
                8882 => assert_eq!(life(g).1, 39),
                8916 => {
                    assert_eq!(life(g).0, 39);
                    assert_eq!(hand(g, A), 1)
                }
                _ => assert_eq!(grave(g, A, BE), 1),
            }
        }
        8864 => {
            r.cast(g, A, "Opt", None);
            assert!(kw(g, x, Keyword::Flying) || kw(g, x, Keyword::Lifelink))
        }
        8866 | 8888 => {
            if i == 8866 {
                super::early::specialize("Skanos, Dragon Vassal");
            }
            turn(g, r);
            let c = find(g, BE);
            r.target = Some(obj(c));
            r.attack(g, A, &[x, c], foe);
            assert_eq!(
                stat(g, c),
                (2 + body(g).0, if i == 8888 { 2 + body(g).0 } else { 2 })
            )
        }
        8867 | 8875 | 8885 | 8911 | 8914 | 8921 | 8922 => {
            let c = find(g, ally());
            if i == 8911 {
                add(g, c, CounterKind::P1P1)
            }
            kill(g, r, c);
            match i {
                8867 => {
                    assert_eq!(life(g).0, 39);
                    assert_eq!(hand(g, A), 1)
                }
                8875 | 8922 => assert_eq!(plus(g, x), 1),
                8885 => assert_eq!(life(g).0, 44),
                8911 | 8914 => assert_eq!(hand(g, A), 1),
                _ => assert_eq!(life(g), (41, 39)),
            }
        }
        8868 | 8879 | 8887 => {
            let c = find(g, ally());
            if i != 8887 {
                turn(g, r)
            }
            let h = hand(g, A);
            use_ability(g, r, x, c);
            match i {
                8868 => assert_eq!(hand(g, A), h + 2),
                8879 => {
                    let k = hand(g, B);
                    atk(g, r, c);
                    after(g, r);
                    assert_eq!(hand(g, B) + 1, k)
                }
                _ => {
                    kill(g, r, c);
                    assert_eq!(life(g).0, 43)
                }
            }
        }
        8869 => {
            turn(g, r);
            let pt = body(g);
            r.until(g, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            submit(
                g,
                Action::DeclareAttackers {
                    attackers: vec![(x, foe)],
                },
            );
            assert!(!g.stack.is_empty());
            r.settle(g);
            assert_eq!(body(g).0, pt.0 + i32::from(kw(g, x, Keyword::Flying)))
        }
        8870 => {
            atk(g, r, find(g, BE));
            after(g, r);
            assert_eq!(hand(g, A), before + 1)
        }
        8871 => {
            let c = find(g, BE);
            r.target = Some(obj(c));
            r.phase(g, A, Step::BeginCombat);
            assert!(kw(g, c, Keyword::Deathtouch));
            assert_eq!(stat(g, c), (3, 2))
        }
        8872 | 8876 => {
            turn(g, r);
            let c = find(g, BA);
            r.target = Some(obj(c));
            atk(g, r, x);
            after(g, r);
            assert_eq!(g.obj(c).damage, if i == 8872 { 3 } else { 1 })
        }
        8873 | 8874 | 8890 => {
            let c = if i == 8874 {
                find(g, BA)
            } else {
                find(g, "Forest")
            };
            r.target = Some(obj(c));
            r.cast(g, A, "Ageless Guardian", None);
            match i {
                8873 => assert_eq!(stat(g, c), (3, 3)),
                8874 => assert_eq!(g.obj(c).damage, 1),
                _ => assert_eq!(count(g, &g.player(A).hand, "Pacifism"), 1),
            }
        }
        8877 | 8891 | 8903 | 8942 => {
            turn(g, r);
            let c = if i == 8891 { find(g, "Muck Rats") } else { x };
            let pt = stat(g, c);
            let blocker = find(g, BA);
            atk(g, r, c);
            block(g, r, c, &[blocker]);
            match i {
                8877 => assert_eq!(body(g), (pt.0 + 1, pt.1 + 1)),
                8891 => assert_eq!(bump(g, c), pt.0 + 2),
                8903 => assert_eq!(grave(g, B, "Island"), 1),
                _ => assert_eq!(stat(g, blocker), (2, 4)),
            }
        }
        8878 => {
            r.target = Some(obj(g.player(A).graveyard[0]));
            finish(g, r);
            assert_eq!(token_count(g), 2);
            assert_eq!(count(g, &g.player(A).hand, "Nest Invader"), 1)
        }
        8880 => {
            assert!(kw(g, find(g, BE), Keyword::Shroud));
            atk(g, r, find(g, BE));
            assert_eq!(grave(g, A, n), 1)
        }
        8881 => {
            turn(g, r);
            let l = top(g);
            atk(g, r, x);
            assert_eq!(l, top(g) + 1)
        }
        8883 | 8893 | 8894 | 8900 | 8905 | 8909 | 8926 | 8927 | 8946 => {
            turn(g, r);
            let c = match i {
                8900 | 8905 | 8946 => find(g, BE),
                8927 => find(g, "Llanowar Elves"),
                _ => x,
            };
            let a = stat(g, c);
            r.target = Some(obj(c));
            atk(g, r, if i == 8900 || i == 8905 { c } else { x });
            let (p, t) = match i {
                8883 => (2, 2),
                8894 | 8905 => (1, 0),
                8927 => (2, 1),
                _ => (1, 1),
            };
            assert_eq!(stat(g, c), (a.0 + p, a.1 + t))
        }
        8884 | 8906 => {
            r.cast(g, A, "Colossal Dreadmaw", None);
            if i == 8884 {
                assert_eq!(plus(g, x), 2)
            } else {
                assert_eq!(hand(g, A), 1)
            }
        }
        8886 | 8913 => {
            let c = find(g, BA);
            assert!(g.obj(c).tapped);
            if i == 8913 {
                assert!(!g.obj(c).counters.is_empty())
            }
        }
        8889 | 8907 => {
            turn(g, r);
            r.target = Some(obj(x));
            atk(g, r, x);
            assert!(kw(
                g,
                x,
                if i == 8889 {
                    Keyword::Deathtouch
                } else {
                    Keyword::Flying
                }
            ))
        }
        8892 => {
            let p = body(g);
            r.cast(g, A, "Burning-Tree Emissary", None);
            assert_eq!(body(g), (p.0 + 1, p.1 + 1))
        }
        8895 => {
            kill(g, r, find(g, enemy()));
            assert_eq!(count(g, &g.player(A).library, n), 1)
        }
        8896 => {
            turn(g, r);
            atk(g, r, x);
            let generated: Vec<_> = g
                .battlefield
                .iter()
                .filter(|&&c| g.obj(c).token_card && g.obj(c).controller == A)
                .collect();
            assert_eq!(generated.len(), 1);
            assert!(matches!(
                g.obj(*generated[0]).card.name.as_str(),
                "Skitter Eel"
                    | "Skittering Crustacean"
                    | "Ruin Crab"
                    | "Charix, the Raging Isle"
                    | "Scuttletide"
                    | "Heartstone"
            ))
        }
        8898 => {
            let c = find(g, BE);
            atk(g, r, c);
            kill(g, r, c);
            assert_eq!(count(g, &g.player(A).exile, BE), 1);
            assert_eq!(token_count(g), 1)
        }
        8899 => {
            let c = find(g, BA);
            r.target = Some(obj(c));
            r.cast(g, A, "Yew Spirit", None);
            assert_eq!(stat(g, c), (7, 1))
        }
        8901 | 8923 => {
            turn(g, r);
            let c = find(g, BA);
            r.target = Some(obj(c));
            atk(g, r, x);
            assert!(g.obj(c).tapped)
        }
        8902 => {
            upkeep(g, r);
            assert_eq!(g.player(A).pool.count(5), 2)
        }
        8904 => {
            r.target = Some(foe);
            upkeep(g, r);
            assert_eq!(life(g).1, 39)
        }
        8910 => {
            let c = find(g, BE);
            r.target = Some(foe);
            atk(g, r, c);
            assert!(kw(g, c, Keyword::Menace))
        }
        8912 | 8933 => {
            atk(g, r, find(g, BE));
            if i == 8912 {
                finish(g, r)
            }
            assert_eq!(token_count(g), 1)
        }
        8915 => {
            r.phase(g, B, Step::Main1);
            let c = find(g, enemy());
            r.mana(g, c);
            r.settle(g);
            assert_eq!(grave(g, B, enemy()), 1)
        }
        8917 => {
            r.cast(g, A, "Revitalize", None);
            assert_eq!(plus(g, x), 1)
        }
        8918 => {
            let c = find(g, BE);
            atk(g, r, c);
            block(g, r, c, &[find(g, enemy())]);
            after(g, r);
            assert_eq!(plus(g, c), 1)
        }
        8919 => {
            assert_eq!(g.obj(find(g, BA)).controller, A);
            r.accept = false;
            upkeep(g, r);
            assert_eq!(grave(g, A, n), 1)
        }
        8920 | 8929 => {
            turn(g, r);
            let l = top(g);
            atk(g, r, x);
            assert_eq!(top(g) + 1, l);
            assert_eq!(grave(g, A, "Plains"), 1)
        }
        8924 => {
            let pt = body(g);
            r.cast(g, A, "Giant Growth", Some(obj(x)));
            assert_eq!(body(g), (pt.0 + 4, pt.1 + 3));
            assert!(kw(g, x, Keyword::FirstStrike))
        }
        8925 => assert_eq!(count(g, &g.player(A).hand, "Shock"), 1),
        8928 | 8930 => {
            kill(g, r, find(g, ME));
            if i == 8928 {
                assert_eq!(hand(g, A), 1)
            } else {
                assert_eq!(plus(g, x), 1)
            }
        }
        8931 => {
            submit(
                g,
                Action::PlayLand {
                    card: g.player(A).hand[0],
                    back: false,
                },
            );
            r.until(g, |s| s.step == Step::End && !s.stack.is_empty());
            assert_eq!(g.stack.last().unwrap().source, x);
            r.settle(g)
        }
        8932 => {
            let mut f = row["fixture"].clone();
            f["players"][0]["hand"]
                .as_array_mut()
                .unwrap()
                .push(json!("Test Adventure"));
            let mut db=practice::catalog_db(&["Name:Test Adventure\nManaCost:G\nTypes:Creature Human\nPT:1/1\nAlternateMode:Adventure\nALTERNATE\nName:Test Story\nManaCost:G\nTypes:Instant Adventure\nA:SP$ Draw | NumCards$ 1 | SpellDescription$ Draw a card."]);
            let mut game = scenario::build(&mut db, &serde_json::from_value(f).unwrap()).unwrap();
            r.cast(&mut game, A, n, None);
            r.cast(&mut game, A, "Test Adventure", None);
            assert_eq!(plus(&game, find(&game, n)), 1)
        }
        8934 | 8943 => {
            let l = top(g);
            r.cast(g, A, ME, None);
            finish(g, r);
            assert_eq!(top(g) + 1, l);
            if i == 8943 {
                assert!(g
                    .battlefield
                    .iter()
                    .any(|&id| g.obj(id).card.name == "Plains" && g.obj(id).tapped))
            }
        }
        8935 => {
            r.phase(g, B, Step::Main1);
            r.cast(g, B, BE, None);
            assert_eq!(token_count(g), 1);
            assert_eq!(
                stat(
                    g,
                    *g.battlefield.iter().find(|&&id| g.obj(id).token).unwrap()
                ),
                (1, 1)
            )
        }
        8936 | 8937 => {
            finish(g, r);
            if i == 8936 {
                assert_eq!(hand(g, A), 1)
            } else {
                assert_eq!(life(g).0, 42)
            }
        }
        8938 | 8940 => {
            r.accept = false;
            upkeep(g, r);
            assert_eq!(grave(g, A, n), 1)
        }
        8939 => {
            turn(g, r);
            let l = top(g);
            atk(g, r, x);
            assert_eq!(top(g) + 1, l)
        }
        8941 => {
            let c = find(g, BE);
            let p = plus(g, x);
            assert!(p > 0);
            r.cast(g, A, "Snakeskin Veil", Some(obj(c)));
            assert_eq!(plus(g, x), p + 1)
        }
        8944 => {
            upkeep(g, r);
            assert_eq!((grave(g, A, "Plains"), grave(g, B, "Plains")), (1, 1))
        }
        8945 => {
            turn(g, r);
            use_ability(g, r, find(g, "+2 Mace"), x);
            let l = top(g);
            atk(g, r, x);
            assert_eq!(top(g) + 1, l)
        }
        8948 => {
            turn(g, r);
            r.target = Some(obj(g.player(B).graveyard[0]));
            atk(g, r, x);
            after(g, r);
            assert_eq!(count(g, &g.player(B).exile, "Island"), 1)
        }
        8949 => {
            let c = find(g, ally());
            atk(g, r, c);
            kill(g, r, c);
            assert!(!g.obj(find(g, BE)).tapped);
            r.until(g, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            assert_eq!(g.active, A)
        }
        _ => panic!("{n}"),
    }
}
