// Real turn transitions and payments for the legendary and noncreature transform fixtures.
use super::*;
use mtg_engine::{
    card::{CounterKind, Keyword::*},
    Choices,
    Target::{Object as O, Player as P},
    Zone::{self, *},
};
const BEAR: &str = "Runeclaw Bear";
const BAL: &str = "Rumbling Baloth";
const MEM: &str = "Memnite";
const DRAKE: &str = "Wind Drake";
fn quiet(g: &Game) -> bool {
    g.stack.is_empty()
        && g.cast_window().is_none()
        && matches!(g.pending(), Decision::Priority { .. })
}
fn one(t: Target) -> Choices {
    Choices::targets(vec![vec![t]])
}
fn free() -> Choices {
    Choices::default()
}
#[derive(Clone)]
struct Test {
    g: Game,
    aim: Target,
    prefer: &'static str,
    yes: bool,
}
impl Test {
    #[track_caller]
    fn play(&mut self, a: Action) {
        let p = self.g.pending().player().unwrap();
        self.g
            .submit(p, a.clone())
            .unwrap_or_else(|e| panic!("{a:?} at {:?}: {e:?}", self.g.pending()));
    }
    #[track_caller]
    fn until(&mut self, done: impl Fn(&Game) -> bool) {
        for _ in 0..280 {
            if done(&self.g) {
                return;
            }
            let a = match self.g.pending() {
                Decision::Priority { .. }
                    if self.prefer == "Shock" && self.g.cast_window().is_some() =>
                {
                    let w = self.g.cast_window().unwrap();
                    Action::Cast {
                        card: w.card,
                        choices: Choices {
                            alt: Some(w.alt),
                            ..one(P(B))
                        },
                    }
                }
                Decision::Arrange {
                    cards,
                    purpose: Purpose::Scry | Purpose::Surveil,
                    ..
                } if matches!(self.prefer, "scry" | "surveil") => Action::Arrange {
                    piles: vec![vec![], cards],
                },
                Decision::PickTargets {
                    options, min, max, ..
                } if min <= 1 && max > 0 && options.contains(&self.aim) => Action::PickTargets {
                    targets: vec![self.aim],
                },
                Decision::PickOptions { options, .. }
                    if options
                        == [
                            mtg_engine::decision::Opt::Yes,
                            mtg_engine::decision::Opt::No,
                        ] =>
                {
                    Action::yes(self.yes)
                }
                Decision::PickCards {
                    mut options,
                    min,
                    max,
                    purpose,
                    ..
                } => {
                    options.sort_by_key(|&x| self.g.obj(x).card.name != self.prefer);
                    let n = match purpose {
                        Purpose::Search | Purpose::Dig => max,
                        _ => {
                            if !self.prefer.is_empty()
                                && options
                                    .first()
                                    .is_some_and(|&x| self.g.obj(x).card.name == self.prefer)
                            {
                                min.max(1).min(max)
                            } else {
                                min
                            }
                        }
                    };
                    options.truncate(n);
                    Action::PickCards { cards: options }
                }
                _ => mtg_engine::scenario::default_answer(&self.g).unwrap().1,
            };
            self.play(a)
        }
        panic!("stuck {:?} {:?}", self.g.step, self.g.pending())
    }
    #[track_caller]
    fn run(&mut self, a: Action) {
        self.play(a);
        self.until(quiet)
    }
    fn phase(&mut self, p: PlayerId, s: Step) {
        self.until(|g| g.active == p && g.step == s && quiet(g))
    }
    fn next(&mut self) {
        self.phase(B, Step::Main1);
        self.phase(A, Step::Main1)
    }
    fn combat(&mut self) {
        self.phase(A, Step::BeginCombat)
    }
    fn post(&mut self) {
        self.phase(A, Step::Main2)
    }
    fn end(&mut self) {
        self.phase(A, Step::End)
    }
    fn attack(&mut self, ids: &[ObjectId]) {
        self.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
        self.run(Action::DeclareAttackers {
            attackers: ids.iter().map(|&x| (x, P(B))).collect(),
        })
    }
    #[track_caller]
    fn find(&self, p: PlayerId, z: Zone, n: &str) -> ObjectId {
        let s = self.g.player(p);
        let ids = match z {
            Hand => &s.hand,
            Graveyard => &s.graveyard,
            Battlefield => &self.g.battlefield,
            Library => &s.library,
            Exile => &s.exile,
            _ => panic!(),
        };
        *ids.iter()
            .find(|&&x| {
                self.g.obj(x).card.name == n && (z != Battlefield || self.g.obj(x).controller == p)
            })
            .unwrap_or_else(|| panic!("missing {p:?} {n} {z:?}"))
    }
    #[track_caller]
    fn own(&self, n: &str) -> ObjectId {
        self.find(A, Battlefield, n)
    }
    fn foe(&self, n: &str) -> ObjectId {
        self.find(B, Battlefield, n)
    }
    fn hand(&self) -> usize {
        self.g.player(A).hand.len()
    }
    fn life(&self) -> (i32, i32) {
        (self.g.player(A).life, self.g.player(B).life)
    }
    fn yard(&self) -> usize {
        self.g.player(A).graveyard.len()
    }
    fn tok(&self, sub: &str) -> Vec<ObjectId> {
        self.g
            .permanents_of(A)
            .into_iter()
            .filter(|&x| self.g.obj(x).token && self.g.characteristics(x).types.has_subtype(sub))
            .collect()
    }
    fn stats(&self, x: ObjectId) -> (i32, i32) {
        let c = self.g.card_view(x);
        (c.power.unwrap(), c.toughness.unwrap())
    }
    fn has(&self, x: ObjectId, k: mtg_engine::card::Keyword) -> bool {
        self.g.card_view(x).keywords.contains(&k)
    }
    fn counter(&self, x: ObjectId, c: CounterKind) -> i32 {
        self.g.obj(x).counters.get(&c).copied().unwrap_or(0)
    }
    fn plus(&self, x: ObjectId) -> i32 {
        self.counter(x, CounterKind::P1P1)
    }
    fn named(&self, x: ObjectId, n: &str) -> i32 {
        self.counter(x, CounterKind::Named(n.to_string()))
    }
    fn tapped(&self, x: ObjectId) -> bool {
        self.g.obj(x).tapped
    }
    fn legal(&self, x: ObjectId) -> Vec<Action> {
        self.g.legal_actions_of_card(A, x)
    }
    #[track_caller]
    fn act(&mut self, x: ObjectId, i: usize, c: Choices) {
        self.run(Action::Activate {
            source: x,
            index: i,
            choices: c,
        })
    }
    #[track_caller]
    fn auto(&mut self, x: ObjectId, i: usize) {
        let a = self
            .legal(x)
            .into_iter()
            .find(|a| matches!(a,Action::Activate{index,..} if *index==i))
            .unwrap_or_else(|| {
                panic!(
                    "no activation {i} at {} {:?}",
                    self.g.obj(x).def.name,
                    self.legal(x).first()
                )
            });
        self.run(a)
    }
    #[track_caller]
    fn mana(&mut self, x: ObjectId, i: usize) -> u32 {
        let before = self.g.player(A).pool.total();
        let a = self
            .legal(x)
            .into_iter()
            .find(|a| matches!(a,Action::ActivateMana{index,..}if *index==i))
            .unwrap_or(Action::ActivateMana {
                source: x,
                index: i,
                color: matches!(
                    self.g.obj(x).def.name.as_str(),
                    "Sanctum of the Sun"
                        | "Brigid, Doun's Mind"
                        | "Lost Vale"
                        | "The Core"
                        | "Primal Wellspring"
                )
                .then_some(mtg_engine::mana::Color::W),
            });
        self.run(a);
        self.g.player(A).pool.total() - before
    }
    // Branch from the same paid entry, preserving the original table for the transform route.
    fn produced(
        &self,
        src: ObjectId,
        index: usize,
        color: Option<mtg_engine::mana::Color>,
        slot: usize,
        n: u32,
    ) {
        let mut test = self.clone();
        let before = test.g.player(A).pool.count(slot);
        test.run(Action::ActivateMana {
            source: src,
            index,
            color,
        });
        assert_eq!(test.g.player(A).pool.count(slot), before + n);
        assert!(test.tapped(src));
    }
    fn resistant(&self, src: ObjectId, db: &mut mtg_engine::CardDb) {
        let mut u = self.clone();
        assert!(u.has(src, Hexproof));
        u.g.create_card(B, db.get("Mountain").unwrap(), Battlefield);
        let spell = u.g.create_card(B, db.get("Shock").unwrap(), Hand);
        u.phase(B, Step::Main1);
        assert!(u
            .g
            .clone()
            .submit(B, Action::cast(spell, vec![O(src)]))
            .is_err());
        u.run(Action::cast(spell, vec![O(u.own(MEM))]));
    }
    fn menace(&self, src: ObjectId, db: &mut mtg_engine::CardDb) {
        let mut u = self.clone();
        assert!(u.has(src, Menace));
        let b1 = u.g.create_card(B, db.get(DRAKE).unwrap(), Battlefield);
        let b2 = u.g.create_card(B, db.get(DRAKE).unwrap(), Battlefield);
        if !u.has(src, Haste) {
            u.yes = false;
            u.next();
        }
        u.attack(&[src]);
        u.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
        assert!(u
            .g
            .clone()
            .submit(
                B,
                Action::DeclareBlockers {
                    blocks: vec![(b1, src)]
                }
            )
            .is_err());
        u.play(Action::DeclareBlockers {
            blocks: vec![(b1, src), (b2, src)],
        });
    }
    fn enemy_attack(&mut self, id: ObjectId) {
        self.until(|g| g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. }));
        self.run(Action::DeclareAttackers {
            attackers: vec![(id, P(A))],
        });
        self.until(|g| quiet(g) && g.pending().player() == Some(A));
    }
    fn raise(&mut self, y: ObjectId, goal: i32, choice: Choices) {
        for _ in 0..9 {
            let old = self.counter(y, CounterKind::loyalty());
            if old >= goal {
                return;
            }
            self.act(y, 0, choice.clone());
            assert!(self.counter(y, CounterKind::loyalty()) > old);
            self.next()
        }
        panic!("loyalty threshold");
    }
    #[track_caller]
    fn spell(&mut self, n: &str, t: Vec<Target>) {
        self.run(Action::cast(self.find(A, Hand, n), t))
    }
    fn shock(&mut self, t: Target) {
        self.spell("Shock", vec![t])
    }
    fn kill(&mut self, x: ObjectId) {
        self.spell("Murder", vec![O(x)])
    }
    fn land(&mut self) {
        self.run(Action::PlayLand {
            card: self.find(A, Hand, "Forest"),
            back: false,
        })
    }
    #[track_caller]
    fn creature_back(&self, src: ObjectId, back: &str, legendary: bool) {
        use mtg_engine::card::{CardType, Supertype};
        assert!(!self.g.obj(src).card.types.has(CardType::Creature));
        let c = self.g.characteristics(src);
        assert_eq!(c.name, back);
        assert!(c.types.has(CardType::Creature));
        assert_eq!(c.types.has_supertype(Supertype::Legendary), legendary);
        if legendary {
            // Use the exact live back definition as a second permanent. The original
            // retains its transform history and must revert to its front in the graveyard.
            let mut u = self.clone();
            let second = u.g.create_card(A, u.g.obj(src).def.clone(), Battlefield);
            u.until(|g| {
                matches!(
                    g.pending(),
                    Decision::PickCards {
                        purpose: Purpose::LegendKeep,
                        ..
                    }
                )
            });
            let Decision::PickCards {
                player,
                options,
                min,
                max,
                ..
            } = u.g.pending()
            else {
                unreachable!()
            };
            assert_eq!((player, min, max), (A, 1, 1));
            assert!(options.len() == 2 && options.contains(&src) && options.contains(&second));
            assert!(u
                .g
                .clone()
                .submit(
                    A,
                    Action::PickCards {
                        cards: vec![src, second]
                    }
                )
                .is_err());
            u.play(Action::PickCards {
                cards: vec![second],
            });
            u.face(second, Battlefield, back);
            u.face(src, Graveyard, &self.g.obj(src).card.name);
        }
        // Avoid changing the later card-specific scenario, including saga chapters.
        let mut u = self.clone();
        u.yes = false;
        if !u.has(src, Haste) {
            u.next();
        }
        u.face(src, Battlefield, back);
        assert!(u.g.attack_candidates().contains(&src));
        if back == "The Grim Captain" {
            u.yes = true;
            u.prefer = "Colossal Dreadmaw";
        }
        u.attack(&[src]);
        assert_eq!(u.tapped(src), !u.has(src, Vigilance));
        let power = u.stats(src).0;
        assert!(power > 0);
        let (controller, opponent) = u.life();
        let lifelink = u.has(src, Lifelink);
        let attackers = &u.g.combat.as_ref().unwrap().attackers;
        assert!(attackers.contains(&(src, P(B))));
        let added = if back == "The Grim Captain" {
            let companion = u.own("Colossal Dreadmaw");
            assert!(u.tapped(companion));
            assert!(attackers.contains(&(companion, P(B))));
            assert_eq!(attackers.len(), 2);
            assert_eq!(u.stats(companion), (6, 6));
            6
        } else {
            assert_eq!(attackers.len(), 1);
            0
        };
        u.post();
        assert_eq!(u.life().1, opponent - power - added);
        if lifelink {
            assert_eq!(u.life().0, controller + power);
        }
    }
    #[track_caller]
    fn face(&self, source: ObjectId, z: Zone, n: &str) -> ObjectId {
        let mut id = source;
        while let Some(next) = self.g.obj(id).moved_to {
            assert_ne!(next, id);
            id = next;
        }
        assert_eq!(
            self.g.obj(id).zone,
            z,
            "{} changed zone",
            self.g.obj(id).card.name
        );
        assert_eq!(self.g.obj(id).def.name, n);
        id
    }
}
pub(super) fn check(g: Game, row: &Value, db: &mut mtg_engine::CardDb) {
    let i = row["dusk"].as_u64().unwrap();
    let n = row["name"].as_str().unwrap();
    let back = row["back"].as_str().unwrap();
    assert_eq!(g.obj(g.player(A).hand[0]).card.name, n);
    let spec = serde_json::from_value(row["dusk_fixture"].clone()).unwrap();
    let mut g = mtg_engine::scenario::build(db, &spec).unwrap();
    if i == 81 {
        g.create_card(A, db.get("Icy Manipulator").unwrap(), Battlefield);
    }
    if i == 152 {
        for _ in 0..7 {
            g.create_card(A, db.get("Forest").unwrap(), Graveyard);
        }
    }
    let mut t = Test {
        g,
        aim: P(B),
        prefer: "",
        yes: true,
    };
    let h = t.find(A, Hand, n);
    let b = t.own(BEAR);
    let m = t.own(MEM);
    let d = t.foe(DRAKE);
    let f = t.foe(BAL);
    let target = match i {
        27 | 123 => one(P(B)),
        69 | 100 | 116 => one(O(b)),
        _ => free(),
    };
    t.aim = match i {
        0 | 66 | 77 | 113 => O(d),
        32 => O(t.own("Craw Wurm")),
        35 | 52 | 62 | 114 | 126 | 141 | 142 => O(b),
        105 => O(t.find(A, Graveyard, "Craw Wurm")),
        51 => O(t.find(A, Graveyard, "Raging Goblin")),
        54 => O(t.find(A, Graveyard, "Pacifism")),
        _ => P(B),
    };
    t.prefer = match i {
        1 | 50 => DRAKE,
        4 => BEAR,
        86 => "Forest",
        108 => MEM,
        _ => "",
    };
    let converted = matches!(i, 5 | 14 | 65 | 99 | 120 | 122 | 144);
    if matches!(i, 13 | 56 | 154) {
        t.run(Action::PlayLand {
            card: h,
            back: false,
        })
    } else {
        t.run(Action::Cast {
            card: h,
            choices: Choices {
                face: converted.then_some(0),
                ..target
            },
        })
    }
    let x = t.face(
        h,
        if matches!(i, 41 | 123) {
            Graveyard
        } else {
            Battlefield
        },
        if converted { back } else { n },
    );
    let flipped = |t: &Test| {
        let src = t.face(x, Battlefield, back);
        if matches!(
            i,
            4 | 9
                | 25
                | 26
                | 27
                | 32
                | 38
                | 41
                | 53
                | 56
                | 59
                | 62
                | 70
                | 83
                | 93
                | 106
                | 113
                | 115
                | 116
                | 119
                | 123
                | 125
                | 136
                | 145
                | 150
                | 154
        ) {
            t.creature_back(src, back, matches!(i, 38 | 113 | 136 | 154));
        }
        src
    };
    let front = |t: &Test| t.face(x, Battlefield, n);
    use mtg_engine::mana::Color;
    // Independent costs and attacks that would change the subsequent transform fixture.
    let mut u = t.clone();
    if matches!(i, 51 | 63 | 110 | 122) {
        t.menace(x, db);
    }
    if matches!(i, 0 | 6 | 58 | 77 | 121) {
        let mut test = t.clone();
        test.g = mtg_engine::scenario::build(db, &spec).unwrap();
        test.phase(B, Step::Main1);
        test.until(|g| g.pending().player() == Some(A));
        test.spell(n, vec![]);
        test.own(n);
    }
    match i {
        2 => {
            u.next();
            u.attack(&[x]);
            assert_eq!(u.tok("Bat").len(), 1);
            assert_eq!(u.g.player(B).hand.len(), 2);
        }
        4 => {
            let id = u.g.create_card(A, db.get("Naturalize").unwrap(), Hand);
            u.run(Action::cast(id, vec![O(x)]));
            let y = u.face(x, Graveyard, n);
            u.act(y, 0, free());
            u.face(y, Hand, n);
        }
        13 => {
            u.next();
            u.produced(x, 0, Some(Color::U), 1, 1);
            u.produced(x, 0, Some(Color::G), 4, 1);
        }
        25 => {
            let mut setup = row["dusk_fixture"].clone();
            setup["players"][0]["life"] = 11.into();
            let game =
                mtg_engine::scenario::build(db, &serde_json::from_value(setup).unwrap()).unwrap();
            u.g = game;
            u.spell(n, vec![]);
            let src = u.own(n);
            u.next();
            u.face(src, Battlefield, n);
            u.run(Action::ActivateMana {
                source: src,
                index: 0,
                color: Some(Color::B),
            });
            assert_eq!(u.life(), (10, 9));
            assert_eq!(u.g.player(A).pool.count(2), 1);
            u.next();
            u.face(src, Battlefield, back);
        }
        26 => {
            u.act(x, 1, one(O(b)));
            assert_eq!(u.stats(b), (3, 3));
        }
        34 => {
            assert_eq!(
                u.g.permanents_of(B)
                    .iter()
                    .filter(
                        |&&z| u.g.obj(z).token && u.g.characteristics(z).types.has_subtype("Plant")
                    )
                    .count(),
                2
            );
        }
        38 => {
            let mut three = row["dusk_fixture"].clone();
            let mut third = three["players"][1].clone();
            third["life"] = 2.into();
            three["players"].as_array_mut().unwrap().push(third);
            u.g = mtg_engine::scenario::build(db, &serde_json::from_value(three).unwrap()).unwrap();
            u.g.create_card(A, db.get("Shock").unwrap(), Hand);
            u.spell(n, vec![]);
            let blade = u.own(n);
            let host = u.own(BEAR);
            u.act(blade, 0, one(O(host)));
            u.attack(&[host]);
            u.post();
            u.face(blade, Battlefield, back);
            assert_eq!(u.plus(blade), 0);
            u.shock(P(PlayerId(2)));
            assert_eq!(u.plus(blade), 13);
        }
        40 | 72 | 78 | 143 => {
            u.yes = false;
            u.next();
            front(&u);
            u.yes = true;
            u.prefer = "surveil";
            let hand = u.hand();
            let deck = u.g.player(A).library.len();
            let yard = u.yard();
            u.attack(&[x]);
            match i {
                40 => assert_eq!(u.g.player(A).library.len() + 1, deck),
                72 => assert!(u.hand() >= hand && u.g.player(A).library.len() < deck),
                78 => assert_eq!(u.yard(), yard + 1),
                _ => assert_eq!(u.g.player(A).library.len() + 2, deck),
            }
        }
        44 | 125 => u.produced(x, 0, Some(Color::U), 1, 1),
        56 | 154 => u.produced(x, 0, None, 5, 1),
        64 => {
            let human = u.tok("Human")[0];
            u.act(x, 0, one(O(human)));
            assert!(u.has(human, Lifelink));
        }
        80 => {
            u.act(x, 0, free());
            assert_eq!(u.yard(), 4);
            assert_eq!(u.hand(), 0);
        }
        83 => u.produced(x, 0, Some(Color::R), 3, 1),
        92 => u.produced(x, 0, None, 3, 1),
        94 => {
            u.act(x, 0, one(O(b)));
            u.attack(&[b]);
            assert_eq!(u.yard(), 2);
        }
        104 => {
            u.next();
            u.act(x, 0, free());
            assert_eq!(u.yard(), 1);
        }
        108 => {
            u.next();
            let before = u.hand();
            u.attack(&[x]);
            assert_eq!(u.hand(), before + 1);
        }
        127 => {
            u.next();
            u.attack(&[x]);
            assert_eq!(u.tok("Clue").len(), 1);
        }
        128 => {
            u.act(
                x,
                0,
                Choices {
                    sacrifice: vec![m],
                    ..free()
                },
            );
            assert_eq!(u.hand(), 2);
            u.face(m, Graveyard, MEM);
        }
        132 => {
            u.next();
            u.produced(x, 0, Some(Color::U), 1, 1);
        }
        133 => {
            u.next();
            u.produced(x, 0, None, 5, 2);
        }
        136 => {
            u.act(x, 0, free());
            assert_eq!(u.yard(), 6);
        }
        _ => {}
    }
    match i {
        // Aang, Swift Savior
        0 => {
            t.face(d, Exile, DRAKE);
            t.auto(x, 0);
            flipped(&t);
            assert!(t.has(x, Reach));
            t.next();
            t.attack(&[x, b]);
            assert_eq!((t.plus(x), t.plus(b), t.plus(m)), (1, 1, 0));
        }
        // Aang, at the Crossroads
        1 => {
            t.own(DRAKE);
            t.shock(O(b));
            front(&t);
            t.aim = O(t.own("Forest"));
            t.next();
            flipped(&t);
            t.combat();
            assert!(t
                .g
                .permanents_of(A)
                .iter()
                .any(|&id| t.plus(id) == 2 && t.has(id, Vigilance)));
        }
        // Aclazotz, Deepest Betrayal, Ojer Axonil, Deepest Might, Ojer Kaslem, Deepest Growth, Ojer Pakpatiq, Deepest Epoch, Ojer Taq, Deepest Foundation
        2 | 87 | 88 | 89 | 90 => {
            if i == 87 {
                t.shock(P(B));
                assert_eq!(t.life().1, 36)
            }
            t.kill(x);
            let y = flipped(&t);
            assert!(t.tapped(y));
            if i == 89 {
                assert_eq!(t.named(y, "TIME"), 3)
            }
            t.next();
            if i == 2 {
                t.produced(y, 0, None, 2, 1)
            } else {
                assert_eq!(t.mana(y, 0), 1)
            }
            if i == 89 {
                assert_eq!(t.named(y, "TIME"), 2)
            }
            match i {
                2 => {
                    u.g = t.g.clone();
                    u.g.create_card(A, db.get("Forest").unwrap(), Hand);
                    assert!(u
                        .legal(y)
                        .iter()
                        .all(|a| !matches!(a, Action::Activate { .. })));
                }
                87 => {
                    t.next();
                    assert!(!t
                        .legal(y)
                        .iter()
                        .any(|a| matches!(a, Action::Activate { .. })));
                    for _ in 0..2 {
                        t.g.create_card(A, db.get("Shock").unwrap(), Hand);
                        t.shock(P(B))
                    }
                }
                88 => t.next(),
                89 => {
                    for k in (0..2).rev() {
                        t.next();
                        assert!(!t
                            .legal(y)
                            .iter()
                            .any(|a| matches!(a, Action::Activate { .. })));
                        assert_eq!(t.mana(y, 0), 1);
                        assert_eq!(t.named(y, "TIME"), k);
                    }
                    t.next();
                }
                90 => {
                    t.next();
                    t.attack(&[b, m, t.own(BAL)]);
                    t.post();
                }
                _ => unreachable!(),
            }
            t.act(y, 0, free());
            front(&t);
        }
        // Ajani, Nacatl Pariah
        3 => {
            assert_eq!(t.tok("Cat").len(), 1);
            t.shock(O(t.tok("Cat")[0]));
            let y = flipped(&t);
            t.act(y, 1, free());
            assert_eq!(t.tok("Cat").len(), 1);
            t.next();
            t.act(y, 0, free());
            assert_eq!(t.plus(t.tok("Cat")[0]), 1);
            t.next();
            t.act(y, 2, free());
            assert_eq!(t.g.player(B).graveyard.len(), 1);
            assert_ne!(t.g.is_on_battlefield(d), t.g.is_on_battlefield(f));
        }
        // Arcee, Sharpshooter
        5 => {
            t.spell("Giant Growth", vec![O(b)]);
            front(&t);
            assert_eq!(t.plus(x), 1);
            t.act(x, 0, Choices { x: 1, ..one(O(d)) });
            flipped(&t);
            assert_eq!(t.plus(x), 0);
            assert_eq!(t.g.obj(d).damage, 1);
        }
        // Archangel Avacyn
        6 => {
            assert!(t.has(b, Indestructible));
            t.next();
            assert!(!t.has(b, Indestructible));
            t.shock(O(b));
            front(&t);
            t.phase(B, Step::Upkeep);
            flipped(&t);
            assert_eq!(t.life().1, 37);
            t.face(d, Graveyard, DRAKE);
        }
        // Arguel's Blood Fast
        7 => {
            t.act(x, 0, free());
            assert_eq!((t.hand(), t.life().0), (1, 5));
            t.next();
            flipped(&t);
            t.produced(x, 0, None, 2, 1);
            t.act(
                x,
                0,
                Choices {
                    sacrifice: vec![b],
                    ..free()
                },
            );
            assert_eq!(t.life().0, 7);
        }
        // Ashling, Rekindled, Brigid, Clachan's Heart, Eirdu, Carrier of Dawn, Grub, Storied Matriarch, Sygg, Wanderwine Wisdom, Trystan, Callous Cultivator
        8 | 18 | 37 | 51 | 126 | 140 => {
            match i {
                18 => assert_eq!(t.tok("Kithkin").len(), 1),
                51 => {
                    t.find(A, Hand, "Raging Goblin");
                }
                126 => {
                    t.attack(&[b]);
                    t.post();
                    assert_eq!(t.hand(), 1)
                }
                140 => assert_eq!(t.life().0, 42),
                _ => {}
            }
            t.next();
            flipped(&t);
            match i {
                8 => assert_eq!(t.g.player(A).pool.total(), 2),
                51 => {
                    t.prefer = BEAR;
                    t.attack(&[x]);
                    assert_eq!(t.tok("Bear").len(), 1);
                    t.end();
                    assert!(t.tok("Bear").is_empty());
                }
                126 => {
                    assert!(!t.g.can_block_when_attacking(f, x));
                    let shock = t.g.create_card(A, db.get("Shock").unwrap(), Hand);
                    assert!(t
                        .g
                        .clone()
                        .submit(A, Action::cast(shock, vec![O(b)]))
                        .is_err());
                    t.shock(O(d));
                    t.face(d, Graveyard, DRAKE);
                }
                18 => assert_eq!(t.mana(x, 0), 3),
                37 => {
                    t.shock(O(b));
                    assert_eq!(t.stats(t.face(b, Battlefield, BEAR)), (1, 1))
                }
                140 => assert_eq!(t.life().1, 38),
                _ => {}
            }
            t.next();
            front(&t);
        }
        // Autumnal Gloom
        9 => {
            t.act(x, 0, free());
            assert_eq!(t.yard(), 4);
            t.end();
            flipped(&t);
            assert!(t.has(x, Trample) && t.has(x, Hexproof));
            t.resistant(x, db);
        }
        // Ayara, Widow of the Realm
        11 => {
            t.next();
            t.act(
                x,
                0,
                Choices {
                    sacrifice: vec![b],
                    ..one(P(B))
                },
            );
            assert_eq!(t.life(), (42, 38));
            t.aim = O(t.find(A, Graveyard, BEAR));
            t.act(x, 1, free());
            flipped(&t);
            t.combat();
            assert!(t.has(t.own(BEAR), Haste));
            t.end();
            t.face(b, Exile, BEAR);
        }
        // Azor's Gateway
        12 => {
            for (k, name) in ["Forest", "Shock", BEAR, DRAKE, BAL].iter().enumerate() {
                if k > 0 {
                    t.next()
                }
                t.prefer = name;
                t.act(x, 0, free());
                if k < 4 {
                    front(&t);
                }
            }
            flipped(&t);
            assert_eq!(t.life().0, 45);
            assert_eq!(t.mana(x, 0), 45);
        }
        // Balamb Garden, SeeD Academy
        13 => {
            assert!(t.tapped(x));
            t.next();
            t.act(x, 0, free());
            flipped(&t);
            t.next();
            t.auto(x, 0);
            let z = t.hand();
            t.attack(&[x]);
            assert_eq!(t.hand(), z + 1);
        }
        // Blaster, Combat DJ
        14 => {
            assert_eq!(t.plus(x), 3);
            t.next();
            t.act(x, 0, Choices { x: 3, ..one(O(m)) });
            front(&t);
            assert_eq!(t.plus(m), 3);
            assert!(t.has(m, Haste));
        }
        // Blitzwing, Cruel Tormentor
        15 => {
            t.end();
            flipped(&t);
            t.next();
            t.combat();
            assert!(t.has(x, Flying) || t.has(x, Indestructible));
            t.attack(&[x]);
            t.post();
            front(&t);
            t.phase(B, Step::Main1);
            assert!(!t.has(x, Flying) && !t.has(x, Indestructible));
        }
        // Brass's Tunnel-Grinder
        17 => {
            for k in 1..=3 {
                if k > 1 {
                    t.next()
                }
                let victim = if k == 1 {
                    b
                } else if k == 2 {
                    m
                } else {
                    t.own(DRAKE)
                };
                t.shock(O(victim));
                t.end();
                if k < 3 {
                    front(&t);
                    assert_eq!(t.named(x, "BORE"), k)
                }
            }
            flipped(&t);
            assert_eq!(t.mana(x, 0), 1);
        }
        // Cecil, Dark Knight
        19 => {
            t.next();
            t.attack(&[x]);
            t.post();
            flipped(&t);
            assert!(!t.tapped(x) && t.has(x, Lifelink));
            t.next();
            t.attack(&[x, b]);
            assert!(t.has(b, Indestructible));
        }
        // Chalice of Life
        20 => {
            t.act(x, 0, free());
            flipped(&t);
            assert_eq!(t.life().0, 30);
            t.next();
            t.act(x, 0, one(P(B)));
            assert_eq!(t.life().1, 35);
        }
        // Chandra, Fire of Kaladesh
        21 => {
            t.next();
            for k in 0..3 {
                t.act(x, 0, one(P(B)));
                if k < 2 {
                    front(&t);
                    t.shock(P(B));
                    assert!(!t.tapped(x))
                }
            }
            let y = flipped(&t);
            t.act(y, 0, one(P(B)));
            assert_eq!(t.life().1, 31);
            t.next();
            u = t.clone();
            u.act(y, 1, one(O(d)));
            u.face(d, Graveyard, DRAKE);
            t.raise(y, 7, one(P(B)));
            let hp = t.life().1;
            t.act(y, 2, free());
            assert_eq!(t.life().1, hp - 6);
            t.phase(B, Step::Main1);
            assert_eq!(t.life().1, hp - 9);
        }
        // Clive, Ifrit's Dominant, Dion, Bahamut's Dominant, Jill, Shiva's Dominant, Joshua, Phoenix's Dominant, Terra, Magical Adept
        23 | 30 | 66 | 68 | 129 => {
            if i == 30 {
                assert_eq!(t.tok("Knight").len(), 1)
            }
            if i == 66 {
                t.face(d, Hand, DRAKE);
            }
            if i == 129 {
                assert_eq!(t.yard(), 5)
            }
            t.next();
            t.aim = match i {
                23 => O(d),
                66 => O(b),
                129 => O(t.own("Glorious Anthem")),
                _ => P(B),
            };
            t.act(x, 0, free());
            let y = flipped(&t);
            assert_eq!(t.named(y, "LORE"), 1);
            match i {
                23 => {
                    t.face(d, Graveyard, DRAKE);
                }
                30 => assert!(t.plus(b) == 1 && t.has(b, Flying)),
                68 => assert_eq!(t.life().1, 38),
                129 => assert_eq!(t.stats(b), (4, 4)),
                _ => {}
            }
        }
        // Conqueror's Galleon
        24 => {
            t.next();
            t.auto(x, 0);
            t.attack(&[x]);
            t.post();
            let y = flipped(&t);
            t.produced(y, 0, None, 5, 1);
            let z = t.hand();
            u = t.clone();
            u.act(y, 0, free());
            assert_eq!(u.hand(), z);
            assert_eq!(u.yard(), 1);
            let discarded = u.g.player(A).graveyard[0];
            u.next();
            u.act(y, 2, one(O(discarded)));
            assert_eq!(u.hand(), z + 2);
            t.act(y, 1, free());
            assert_eq!(t.hand(), z + 1);
        }
        // Cryptolith Fragment, Curse of Leeches, Rahilda, Wanted Cutthroat, Tovolar, Dire Overlord
        25 | 27 | 101 | 138 => {
            t.next();
            flipped(&t);
            match i {
                25 => {
                    assert!(t.has(x, Deathtouch));
                    t.attack(&[x]);
                    assert_eq!(t.life().1, 7)
                }
                27 => {
                    assert_eq!(t.life(), (41, 39));
                    assert!(t.has(x, Lifelink))
                }
                101 => assert!(t.has(x, DoubleStrike)),
                _ => {
                    t.act(x, 0, Choices { x: 2, ..one(O(x)) });
                    assert!(t.has(x, Trample));
                }
            }
        }
        // Crystal Fragments
        26 => {
            t.act(x, 0, free());
            let y = flipped(&t);
            assert_eq!(t.named(y, "LORE"), 1);
            assert!(t.has(y, Flying));
        }
        // Cyclonus, the Saboteur
        28 => {
            for k in 1..=3 {
                t.next();
                t.attack(&[x]);
                t.post();
                assert_eq!(t.plus(x), k);
            }
            flipped(&t);
            t.next();
            t.attack(&[x]);
            t.post();
            front(&t);
        }
        // Dennick, Pious Apprentice, Dorothea, Vengeful Victim, Katilda, Dawnhart Martyr
        29 | 33 | 71 => {
            if i == 33 {
                t.next();
                t.attack(&[x]);
                t.post()
            } else if i == 29 {
                t.kill(x)
            } else {
                t.shock(O(x))
            }
            let y = t.face(x, Graveyard, n);
            let c = if i == 29 { free() } else { one(O(b)) };
            t.run(Action::Cast {
                card: y,
                choices: Choices { face: Some(0), ..c },
            });
            let z = flipped(&t);
            match i {
                29 => {
                    assert!(t.has(z, Flying));
                    t.shock(O(m));
                    assert_eq!(t.tok("Clue").len(), 1)
                }
                33 => {
                    t.next();
                    t.attack(&[b]);
                    assert_eq!(t.tok("Spirit").len(), 1)
                }
                _ => assert!(t.has(b, Flying) && t.has(b, Lifelink)),
            }
        }
        // Dormant Grove
        32 => {
            t.combat();
            front(&t);
            t.next();
            t.combat();
            flipped(&t);
            assert!(t.has(b, Vigilance));
            assert_eq!(t.plus(t.own("Craw Wurm")), 2);
        }
        // Dowsing Dagger, Elbrus, the Binding Blade
        34 | 38 => {
            t.act(x, 0, one(O(b)));
            assert_eq!(t.stats(b), if i == 34 { (4, 3) } else { (3, 2) });
            t.attack(&[b]);
            t.post();
            flipped(&t);
            if i == 34 {
                assert_eq!(t.mana(x, 0), 3)
            } else {
                assert!(t.has(x, Intimidate));
                assert!(!t.g.can_block(d, x));
                let flying_artifact =
                    t.g.create_card(B, db.get("Ornithopter").unwrap(), Battlefield);
                assert!(t.g.can_block(flying_artifact, x))
            }
        }
        // Dowsing Device
        35 => {
            assert!(t.has(b, Haste));
            assert_eq!(t.stats(b).0, 3);
            front(&t);
            t.spell(MEM, vec![]);
            flipped(&t);
            assert_eq!(t.stats(b).0, 4);
            t.produced(x, 0, None, 3, 1);
            t.act(x, 0, one(O(b)));
            assert_eq!(t.stats(b).0, 7);
        }
        // Edgar, Charmed Groom
        36 => {
            t.kill(x);
            flipped(&t);
            for k in 1..=3 {
                t.next();
                assert_eq!(t.tok("Vampire").len(), k)
            }
            front(&t);
            assert_eq!(t.stats(t.tok("Vampire")[0]), (2, 2));
        }
        // Elesh Norn
        39 => {
            t.auto(x, 0);
            let y = flipped(&t);
            assert_eq!(t.named(y, "LORE"), 1);
            assert_eq!(t.tok("Phyrexian").len(), 5);
        }
        // Emet-Selch, Unsundered
        40 => {
            assert_eq!(t.yard(), 14);
            t.next();
            flipped(&t);
            let y = t.find(A, Graveyard, "Forest");
            t.run(Action::PlayLand {
                card: y,
                back: false,
            });
            t.face(y, Battlefield, "Forest");
        }
        // Esper Origins
        41 => {
            assert_eq!(t.life().0, 42);
            t.run(Action::Cast {
                card: x,
                choices: Choices {
                    flashback: true,
                    ..free()
                },
            });
            let y = flipped(&t);
            assert_eq!(t.named(y, "FINALITY"), 1);
            assert_eq!(t.life().0, 44);
        }
        // Etali, Primal Conqueror
        42 => {
            t.act(x, 0, free());
            flipped(&t);
            assert!(t.has(x, Indestructible));
            t.next();
            t.attack(&[x]);
            t.until(|g| g.game_over.is_some());
            assert_eq!(t.g.poison(B), 11);
            assert_eq!(t.g.game_over, Some(vec![A]));
        }
        // Exdeath, Void Warlock
        43 => {
            assert_eq!(t.life().0, 43);
            t.end();
            flipped(&t);
            assert_eq!(t.stats(x).0, 6);
            assert!(t.has(x, Trample));
        }
        // Flamewar, Brash Veteran
        45 => {
            t.act(
                x,
                0,
                Choices {
                    sacrifice: vec![m],
                    ..free()
                },
            );
            flipped(&t);
            assert_eq!(t.plus(x), 1);
            assert!(t.has(x, Deathtouch));
            t.menace(x, db);
            t.next();
            t.attack(&[x]);
            t.post();
            front(&t);
            let count = t.g.player(A).exile.len();
            assert!(count > 0);
            t.act(x, 1, free());
            assert_eq!(t.hand(), count);
            assert!(t.g.player(A).exile.is_empty());
        }
        // Garland, Knight of Cornelia
        46 => {
            t.kill(x);
            let y = t.face(x, Graveyard, n);
            t.act(y, 0, free());
            assert!(t.has(flipped(&t), Flying));
        }
        // Goldbug, Humanity's Ally
        47 => {
            t.spell(MEM, vec![]);
            flipped(&t);
            t.next();
            t.attack(&[x, t.own("Elite Vanguard")]);
            front(&t);
            assert_eq!(t.hand(), 2);
        }
        // Grasping Shadows
        48 => {
            for k in 1..=3 {
                if k > 1 {
                    t.next()
                }
                t.attack(&[b]);
                assert!(t.has(b, Lifelink));
                t.post();
                assert_eq!(t.named(x, "DREAD"), k)
            }
            flipped(&t);
            t.produced(x, 0, None, 2, 1);
            let z = t.hand();
            t.act(x, 0, free());
            assert_eq!(t.hand(), z + 1);
        }
        // Grist, Voracious Larva
        49 => {
            t.spell("Zombify", vec![O(t.find(A, Graveyard, BEAR))]);
            let y = flipped(&t);
            u = t.clone();
            u.act(y, 1, one(O(m)));
            u.face(m, Graveyard, MEM);
            t.act(y, 0, free());
            assert_eq!(t.tok("Insect").len(), 1);
            t.next();
            t.raise(y, 6, free());
            let old = t.tok("Insect").len();
            let copies =
                t.g.player(A)
                    .graveyard
                    .iter()
                    .filter(|&&id| {
                        t.g.obj(id)
                            .card
                            .types
                            .has(mtg_engine::card::CardType::Creature)
                    })
                    .count();
            assert!(copies > 0);
            t.act(y, 2, free());
            assert_eq!(t.tok("Insect").len(), old + copies + 1);
            assert!(t.tok("Insect").iter().all(|&z| t.stats(z) == (1, 1)));
        }
        // Growing Rites of Itlimoc
        50 => {
            assert_eq!(t.hand(), 1);
            t.end();
            flipped(&t);
            t.produced(x, 0, None, 4, 1);
            assert_eq!(t.mana(x, 1), 5);
        }
        // Hadana's Climb
        52 => {
            for k in 1..=3 {
                if k > 1 {
                    t.next()
                }
                t.combat();
                assert_eq!(t.plus(b), k);
                if k < 3 {
                    front(&t);
                }
            }
            flipped(&t);
            t.produced(x, 0, Some(Color::U), 1, 1);
            t.act(x, 0, one(O(b)));
            assert_eq!(t.stats(b), (10, 10));
            assert!(t.has(b, Flying));
        }
        // Heirloom Mirror
        53 => {
            for k in 1..=3 {
                if k > 1 {
                    t.next()
                }
                t.auto(x, 0);
                assert_eq!(t.life().0, 40 - k)
            }
            flipped(&t);
            t.act(x, 0, one(O(t.find(A, Graveyard, DRAKE))));
            assert_eq!(t.plus(x), 1);
        }
        // Heliod, the Radiant Dawn
        54 => {
            t.find(A, Hand, "Pacifism");
            t.act(x, 0, free());
            flipped(&t);
            t.phase(B, Step::Main1);
            t.until(|g| g.pending().player() == Some(A));
            t.spell("Pacifism", vec![O(d)]);
            t.own("Pacifism");
        }
        // Henrika Domnathi
        55 => {
            t.until(|g| matches!(g.pending(), Decision::PickOptions { .. }));
            t.run(Action::PickOptions { picks: vec![2] });
            flipped(&t);
            let z = t.stats(x).0;
            t.act(x, 0, free());
            assert_eq!(t.stats(x).0, z + 1);
        }
        // Hostile Hostel
        56 => {
            for k in 0..3 {
                if k > 0 {
                    t.next()
                }
                t.auto(x, 0)
            }
            flipped(&t);
            assert!(!t.tapped(x));
            t.attack(&[x]);
            assert_eq!(t.life(), (41, 39));
            t.act(x, 0, free());
            assert!(t.g.is_phased_out(x));
            t.next();
            assert!(!t.g.is_phased_out(x));
        }
        // Huatli, Poet of Unity
        57 => {
            assert_eq!(t.hand(), 1);
            assert!(matches!(
                t.g.obj(t.g.player(A).hand[0]).card.name.as_str(),
                "Forest" | "Plains" | "Island"
            ));
            t.act(x, 0, free());
            flipped(&t);
            assert_eq!(t.tok("Dinosaur").len(), 2);
        }
        // Jace, Vryn's Prodigy
        60 => {
            t.next();
            t.act(x, 0, free());
            let y = flipped(&t);
            t.act(y, 0, one(O(f)));
            assert_eq!(t.stats(f), (2, 4));
            t.next();
            u = t.clone();
            let spell = u.g.create_card(A, db.get("Shock").unwrap(), Graveyard);
            u.prefer = "Shock";
            u.act(y, 1, one(O(spell)));
            if u.g.obj(spell).zone == Graveyard {
                let action=u.legal(spell).into_iter().find(|a|matches!(a,Action::Cast{choices,..} if choices.targets==one(P(B)).targets)).expect("Jace permission");
                u.run(action);
            }
            u.face(spell, Exile, "Shock");
            assert_eq!(u.life().1, 38);
            t.raise(y, 9, one(O(f)));
            t.act(y, 2, free());
            let old = t.g.player(B).graveyard.len();
            t.g.create_card(A, db.get(MEM).unwrap(), Hand);
            t.spell(MEM, vec![]);
            assert_eq!(t.g.player(B).graveyard.len(), old + 5);
        }
        // Jacob Hauken, Inspector
        61 => {
            t.next();
            t.act(x, 0, free());
            flipped(&t);
            assert_eq!(t.g.player(A).exile.len(), 1);
            t.next();
            assert_eq!(t.g.player(A).exile.len(), 2);
        }
        // Jecht, Reluctant Guardian
        63 => {
            t.next();
            t.attack(&[x]);
            t.post();
            flipped(&t);
            assert_eq!(t.g.player(B).hand.len(), 2);
            assert_eq!(t.hand(), 2);
        }
        // Jerren, Corrupted Bishop
        64 => {
            assert_eq!(t.life().0, 13);
            t.end();
            flipped(&t);
            t.auto(x, 0);
            assert_eq!(t.hand(), 1);
        }
        // Jetfire, Ingenious Scientist
        65 => {
            t.act(x, 0, free());
            front(&t);
            assert_eq!(t.plus(x), 3);
            t.act(
                x,
                0,
                Choices {
                    x: 2,
                    cost_picks: vec![vec![x]],
                    counter_takes: vec![mtg_engine::decision::CounterTake {
                        card: x,
                        kind: CounterKind::P1P1,
                        n: 2,
                    }],
                    ..one(P(A))
                },
            );
            assert_eq!(t.plus(x), 1);
            assert_eq!(t.g.player(A).pool.count(5), 2);
            flipped(&t);
        }
        // Jin-Gitaxias
        67 => {
            t.act(x, 0, free());
            flipped(&t);
            assert_eq!(t.hand(), 14);
        }
        // Journey to Eternity, Radiant Grace, Skin Invasion
        69 | 100 | 116 => {
            t.shock(O(b));
            let y = flipped(&t);
            match i {
                69 => {
                    t.produced(y, 0, Some(Color::U), 1, 1);
                    t.face(b, Battlefield, BEAR);
                    t.act(y, 0, one(O(t.find(A, Graveyard, DRAKE))));
                    t.own(DRAKE);
                }
                100 => {
                    t.phase(B, Step::Main1);
                    let z = t.find(B, Hand, BEAR);
                    t.run(Action::cast(z, vec![]));
                    assert!(t.tapped(t.face(z, Battlefield, BEAR)));
                }
                _ => assert_eq!(t.stats(y), (3, 4)),
            }
        }
        // Kefka, Court Mage
        72 => {
            let count = t.g.permanents_of(B).len();
            t.act(x, 0, free());
            assert_eq!(t.g.permanents_of(B).len() + 1, count);
            flipped(&t);
            let z = t.hand();
            t.shock(P(B));
            assert_eq!(t.hand(), z + 1);
        }
        // Kuja, Genome Sorcerer
        73 => {
            t.end();
            flipped(&t);
            assert_eq!(t.tok("Wizard").len(), 1);
            t.shock(P(B));
            assert_eq!(t.life().1, 36);
        }
        // Kytheon, Hero of Akros
        74 => {
            t.next();
            t.act(x, 0, free());
            assert!(t.has(x, Indestructible));
            t.attack(&[x, b, m]);
            t.post();
            let y = flipped(&t);
            u = t.clone();
            u.act(y, 1, one(O(b)));
            assert!(u.has(b, Indestructible) && !u.tapped(b));
            u = t.clone();
            u.act(y, 0, one(O(d)));
            u.until(|g| g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            assert!(u
                .g
                .clone()
                .submit(B, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
            u.run(Action::DeclareAttackers {
                attackers: vec![(d, O(y))],
            });
            assert!(u.tapped(d));
            t.act(y, 2, free());
            assert_eq!(t.stats(y), (4, 4));
            assert!(t.has(y, Indestructible));
        }
        // Legion's Landing
        75 => {
            assert_eq!(t.tok("Vampire").len(), 1);
            t.attack(&[b, m, t.own(BAL)]);
            flipped(&t);
            t.produced(x, 0, None, 0, 1);
            t.act(x, 0, free());
            assert_eq!(t.tok("Vampire").len(), 2);
        }
        // Liliana, Heretical Healer
        76 => {
            t.shock(O(b));
            let y = flipped(&t);
            assert_eq!(t.tok("Zombie").len(), 1);
            u = t.clone();
            u.act(
                y,
                1,
                Choices {
                    x: 2,
                    ..one(O(u.find(A, Graveyard, BEAR)))
                },
            );
            u.face(b, Battlefield, BEAR);
            t.act(y, 0, free());
            assert_eq!(t.g.player(B).hand.len(), 1);
            t.next();
            t.raise(y, 8, free());
            t.act(y, 2, free());
            t.g.create_card(A, db.get("Shock").unwrap(), Hand);
            t.shock(O(d));
            t.face(d, Graveyard, DRAKE);
            t.end();
            let revived = t.face(d, Battlefield, DRAKE);
            assert_eq!(t.g.obj(revived).controller, A);
        }
        // Ludevic, Necrogenius
        78 => {
            assert_eq!(t.yard(), 2);
            t.act(
                x,
                0,
                Choices {
                    x: 1,
                    cost_picks: vec![vec![t.find(A, Graveyard, DRAKE)]],
                    ..free()
                },
            );
            flipped(&t);
            assert_eq!(t.stats(x), (5, 5));
            assert!(t.has(x, Flying));
        }
        // Matzalantli, the Great Door
        80 => {
            t.act(x, 1, free());
            flipped(&t);
            t.next();
            assert_eq!(t.mana(x, 0), 3);
        }
        // Megatron, Tyrant
        81 => {
            t.attack(&[b]);
            t.post();
            flipped(&t);
            assert_eq!(t.g.player(A).pool.total(), 2);
            assert!(t.stats(x).0 > 0);
            t.next();
            t.prefer = "Icy Manipulator";
            t.aim = O(d);
            t.attack(&[x]);
            t.face(d, Graveyard, DRAKE);
            assert_eq!(t.life().1, 36);
            front(&t);
        }
        // Mysterious Tome
        82 => {
            t.act(x, 0, free());
            flipped(&t);
            assert_eq!(t.hand(), 1);
            t.next();
            t.act(x, 0, one(O(f)));
            front(&t);
            assert!(t.tapped(f));
        }
        // Mystic Skull
        83 => {
            t.act(x, 0, free());
            flipped(&t);
            t.next();
            let land = t.own("Forest");
            t.run(Action::ActivateMana {
                source: land,
                index: 1,
                color: Some(mtg_engine::mana::Color::U),
            });
            assert_eq!(t.g.player(A).pool.total(), 1);
        }
        // Neglected Heirloom
        84 => {
            let z = t.own("Polukranos Reborn");
            t.act(x, 0, one(O(z)));
            assert_eq!(t.stats(z), (5, 6));
            t.act(z, 0, free());
            flipped(&t);
            assert!(t.has(z, FirstStrike));
            assert_eq!(t.stats(z), (9, 9));
        }
        // Nicol Bolas, the Ravager
        85 => {
            assert_eq!(t.g.player(B).hand.len(), 1);
            t.act(x, 0, free());
            let y = flipped(&t);
            t.act(y, 0, free());
            assert_eq!(t.hand(), 2);
            t.next();
            u = t.clone();
            u.act(y, 1, one(O(f)));
            let body = u.face(f, Graveyard, BAL);
            u.next();
            u.act(y, 2, one(O(body)));
            assert_eq!(u.g.obj(u.face(body, Battlefield, BAL)).controller, A);
            t.raise(y, 12, free());
            let before = t.g.player(B).library.len();
            t.act(y, 3, one(P(B)));
            assert_eq!(t.g.player(B).library.len(), 1);
            assert_eq!(t.g.player(B).exile.len(), before - 1);
        }
        // Nissa, Vastwood Seer
        86 => {
            t.land();
            let y = flipped(&t);
            u = t.clone();
            u.act(y, 1, free());
            assert_eq!(u.tok("Elemental").len(), 1);
            let deck = t.g.player(A).library.len();
            t.act(y, 0, free());
            assert_eq!(t.g.player(A).library.len(), deck - 1);
            t.next();
            t.raise(y, 7, free());
            let land = t.own("Forest");
            t.mana(land, 0);
            assert!(t.tapped(land));
            t.act(y, 2, one(O(land)));
            assert!(!t.tapped(land));
            assert_eq!(t.stats(land), (6, 6));
        }
        // Optimus Prime, Hero
        91 => {
            t.kill(x);
            let y = flipped(&t);
            assert!(t.has(y, Trample));
            t.attack(&[b]);
            assert_eq!(t.plus(m), 2);
        }
        // Path of Mettle
        95 => {
            t.face(m, Graveyard, MEM);
            let goblins: Vec<_> =
                t.g.permanents_of(A)
                    .into_iter()
                    .filter(|&id| t.g.obj(id).card.name == "Raging Goblin")
                    .collect();
            t.attack(&goblins);
            flipped(&t);
            t.produced(x, 0, Some(Color::G), 4, 1);
            u = t.clone();
            u.act(x, 1, free());
            assert_eq!(
                goblins
                    .iter()
                    .filter(|&&id| !u.g.is_on_battlefield(id))
                    .count(),
                1
            );
            t.act(x, 0, free());
            assert_eq!(t.life().1, 38);
        }
        // Polukranos Reborn
        96 => {
            t.act(x, 0, free());
            flipped(&t);
            assert!(t.has(x, Lifelink));
            t.kill(x);
            assert_eq!(t.tok("Hydra").len(), 2);
        }
        // Primal Amulet
        97 => {
            for k in 1..=4 {
                t.shock(P(B));
                if k < 4 {
                    front(&t);
                    assert_eq!(t.named(x, "CHARGE"), k)
                }
            }
            flipped(&t);
            assert_eq!(t.named(x, "CHARGE"), 0);
            t.run(Action::ActivateMana {
                source: x,
                index: 0,
                color: Some(Color::R),
            });
            assert_eq!(t.g.player(A).pool.count(3), 1);
            t.shock(P(B));
            assert_eq!(t.life().1, 28);
        }
        // Profane Procession
        98 => {
            for (k, z) in [d, b, f].into_iter().enumerate() {
                if k < 2 {
                    front(&t);
                }
                t.act(x, 0, one(O(z)));
            }
            flipped(&t);
            t.produced(x, 0, Some(Color::B), 2, 1);
            t.prefer = BAL;
            t.act(x, 0, free());
            t.own(BAL);
        }
        // Prowl, Stoic Strategist
        99 => {
            t.spell(MEM, vec![]);
            flipped(&t);
            assert_eq!(t.plus(x), 1);
            t.spell(MEM, vec![]);
            front(&t);
            assert_eq!(t.plus(x), 2);
            t.next();
            t.aim = O(b);
            t.attack(&[x, b]);
            t.face(b, Exile, BEAR);
        }
        // Ral, Monsoon Mage
        102 => {
            for _ in 0..5 {
                t.shock(P(B));
                if t.g.obj(x).moved_to.is_some() {
                    break;
                }
            }
            let y = flipped(&t);
            let l = t.counter(y, CounterKind::loyalty());
            assert!(l > 2);
            u = t.clone();
            let hp = u.life().1;
            u.act(y, 1, one(P(B)));
            assert_eq!(u.life().1, hp - 2);
            t.act(y, 0, free());
            assert_eq!(t.counter(y, CounterKind::loyalty()), l + 1);
            let div = t.g.create_card(A, db.get("Divination").unwrap(), Hand);
            let count = |g: &Game| {
                g.permanents_of(A)
                    .iter()
                    .filter(|&&z| g.obj(z).tapped)
                    .count()
            };
            let before = count(&t.g);
            t.run(Action::cast(div, vec![]));
            assert_eq!(count(&t.g), before + 2);
            t.next();
            t.raise(y, 8, free());
            t.act(y, 2, free());
            assert_eq!(t.g.player(A).exile.len(), 8);
        }
        // Ratchet, Field Medic
        103 => {
            t.aim = O(t.find(A, Graveyard, MEM));
            t.spell("Revitalize", vec![]);
            flipped(&t);
            assert!(t
                .g
                .permanents_of(A)
                .iter()
                .any(|&z| t.g.obj(z).card.name == MEM && t.tapped(z)));
        }
        // Rona, Herald of Invasion
        104 => {
            t.act(x, 1, free());
            flipped(&t);
            assert!(t.has(x, Trample));
            t.next();
            t.shock(O(x));
            assert_eq!(t.hand(), 0);
        }
        // Runo Stromkirk
        105 => {
            t.next();
            flipped(&t);
            t.aim = O(b);
            t.attack(&[x, b]);
            assert_eq!(t.tok("Bear").len(), 1);
        }
        // Search for Azcanta
        107 => {
            t.next();
            flipped(&t);
            t.produced(x, 0, None, 1, 1);
            let z = t.hand();
            t.act(x, 0, free());
            assert_eq!(t.hand(), z + 1);
        }
        // Sephiroth, Fabled SOLDIER
        108 => {
            for _ in 0..3 {
                let z = t.own(MEM);
                t.shock(O(z))
            }
            flipped(&t);
            assert_eq!(t.life(), (44, 36));
            t.shock(O(b));
            assert_eq!(t.life(), (45, 35));
        }
        // Serah Farron
        109 => {
            let z = t.own("Polukranos Reborn");
            let p = t.stats(z).0;
            t.combat();
            flipped(&t);
            assert_eq!(t.stats(z).0, p + 2);
        }
        // Sheoldred
        110 => {
            assert_eq!(t.g.player(B).graveyard.len(), 9);
            t.aim = O(t.foe(DRAKE));
            t.act(x, 0, free());
            flipped(&t);
            assert_eq!(t.g.player(B).graveyard.len(), 10);
        }
        // Sidequest: Card Collection
        111 => {
            assert_eq!(t.yard(), 8);
            t.end();
            flipped(&t);
            t.auto(x, 0);
            assert!(t.has(x, Flying));
        }
        // Sidequest: Catch a Fish
        112 => {
            t.next();
            flipped(&t);
            t.produced(x, 0, None, 0, 1);
            assert_eq!(t.tok("Food").len(), 1);
            t.act(
                x,
                0,
                Choices {
                    sacrifice: t.tok("Food"),
                    ..free()
                },
            );
            assert_eq!(t.plus(b), 1);
        }
        // Sidequest: Hunt the Mark
        113 => {
            t.face(d, Graveyard, DRAKE);
            t.end();
            assert_eq!(t.tok("Treasure").len(), 1);
            for z in [f, t.foe(BEAR)] {
                t.next();
                t.kill(z);
                t.end()
            }
            flipped(&t);
            t.auto(x, 0);
            assert!(t.tapped(x) && t.has(x, Indestructible));
        }
        // Sidequest: Play Blitzball
        114 => {
            t.attack(&[b, t.own(BAL)]);
            assert_eq!(t.stats(b).0, 4);
            t.post();
            flipped(&t);
            assert!(t.has(t.g.obj(x).attached_to.unwrap(), DoubleStrike));
            t.act(x, 0, one(O(m)));
            assert_eq!(t.g.obj(x).attached_to, Some(m));
            assert!(t.has(m, DoubleStrike));
        }
        // Sidequest: Raise a Chocobo
        115 => {
            assert_eq!(t.tok("Bird").len(), 1);
            t.next();
            flipped(&t);
            assert_eq!(t.stats(t.own("Suntail Hawk")).0, 2);
        }
        // Slicer, Hired Muscle
        117 => {
            assert!(t.has(x, DoubleStrike));
            t.until(|g| matches!(g.pending(), Decision::PickOptions { .. }));
            t.run(Action::PickOptions { picks: vec![1] });
            t.phase(A, Step::Main1);
            flipped(&t);
            assert!(t.has(x, FirstStrike));
            t.attack(&[x]);
            t.post();
            front(&t);
        }
        // Sorin of House Markov
        118 => {
            t.spell("Revitalize", vec![]);
            t.post();
            let y = flipped(&t);
            u = t.clone();
            let hp = u.life().1;
            let gain = u.life().0 - 40;
            u.act(y, 1, one(P(B)));
            assert_eq!(u.life().1, hp - gain);
            t.act(y, 0, free());
            assert_eq!(t.tok("Food").len(), 1);
            t.next();
            t.raise(y, 6, free());
            t.act(y, 2, one(O(f)));
            assert_eq!(t.g.obj(f).controller, A);
            assert!(t.g.characteristics(f).types.has_subtype("Vampire"));
        }
        // Soulcipher Board
        119 => {
            for k in 0..3 {
                if k > 0 {
                    t.next()
                }
                t.act(x, 0, free());
                assert_eq!(t.named(x, "OMEN"), 2 - k)
            }
            flipped(&t);
            assert!(t.g.can_block(x, d) && !t.g.can_block(x, f));
            let z = t.hand();
            t.act(x, 0, free());
            assert_eq!(t.hand(), z + 1);
        }
        // Soundwave, Sonic Spy
        120 => {
            t.spell("Giant Growth", vec![O(b)]);
            front(&t);
            assert_eq!(t.tok("Robot").len(), 1);
        }
        // Starscream, Power Hungry
        122 => {
            assert!(t.has(x, Haste) && t.has(x, Menace));
            t.attack(&[x]);
            t.post();
            assert_eq!(t.g.monarch(), Some(B));
            t.next();
            t.attack(&[x]);
            t.post();
            assert_eq!(t.g.monarch(), Some(A));
            front(&t);
            let life = t.life().1;
            t.spell("Divination", vec![]);
            assert_eq!(t.life().1, life - 4);
        }
        // Startled Awake
        123 => {
            assert_eq!(t.g.player(B).graveyard.len(), 13);
            t.act(x, 0, free());
            let y = flipped(&t);
            t.next();
            t.attack(&[y]);
            t.post();
            t.face(y, Hand, n);
        }
        // Storm the Vault
        124 => {
            t.attack(&[b]);
            t.end();
            flipped(&t);
            assert_eq!(t.tok("Treasure").len(), 1);
            t.produced(x, 0, Some(Color::G), 4, 1);
            assert_eq!(t.mana(x, 1), 5);
        }
        // Tamiyo, Inquisitive Student
        127 => {
            t.spell("Divination", vec![]);
            front(&t);
            t.spell("Divination", vec![]);
            let y = flipped(&t);
            let l = t.counter(y, CounterKind::loyalty());
            t.act(y, 0, free());
            assert_eq!(t.counter(y, CounterKind::loyalty()), l + 2);
            u = t.clone();
            u.enemy_attack(f);
            assert_eq!(u.stats(f).0, 3);
            t.next();
            u = t.clone();
            let spell = u.find(A, Graveyard, "Divination");
            u.act(y, 1, one(O(spell)));
            u.face(spell, Hand, "Divination");
            t.raise(y, 7, free());
            let before = t.hand();
            let deck = t.g.player(A).library.len();
            t.act(y, 2, free());
            assert_eq!(t.hand(), before + deck.div_ceil(2));
            assert_eq!(t.g.hand_size_limit(A), None);
        }
        // Tarrian's Journal
        128 => {
            t.act(
                x,
                0,
                Choices {
                    sacrifice: vec![b],
                    ..free()
                },
            );
            t.next();
            t.act(x, 1, free());
            flipped(&t);
            assert_eq!(t.hand(), 0);
            t.next();
            t.produced(x, 0, None, 2, 1);
            t.act(x, 0, free());
            let body = t.find(A, Graveyard, BEAR);
            let cast = t
                .legal(body)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .expect("graveyard permission");
            t.run(cast);
            let creature = t.own(BEAR);
            assert_eq!(t.named(creature, "FINALITY"), 1);
            assert!(t.g.characteristics(creature).types.has_subtype("Vampire"));
        }
        // Thaumatic Compass
        131 => {
            t.act(x, 0, free());
            assert_eq!(t.hand(), 1);
            t.end();
            flipped(&t);
            t.next();
            t.produced(x, 0, None, 5, 1);
            t.enemy_attack(f);
            assert!(t.tapped(f));
            t.act(x, 0, one(O(f)));
            assert!(!t.tapped(f));
            t.phase(B, Step::Main2);
            assert_eq!(t.life().0, 40);
        }
        // The Emperor of Palamecia
        132 => {
            for k in 1..=3 {
                t.spell("Inspiration", vec![P(A)]);
                assert_eq!(t.plus(x), k)
            }
            flipped(&t);
            t.next();
            t.attack(&[x]);
            assert_eq!(t.life().1, 37);
        }
        // The Everflowing Well
        134 => {
            assert_eq!(t.yard(), 8);
            assert_eq!(t.hand(), 2);
            t.next();
            flipped(&t);
            assert_eq!(t.mana(x, 0), 1);
        }
        // Thousand Moons Smithy
        135 => {
            assert_eq!(t.tok("Gnome").len(), 1);
            t.next();
            flipped(&t);
            assert_eq!(t.mana(x, 0), 1);
        }
        // Treasure Map
        139 => {
            t.prefer = "scry";
            for k in 1..=3 {
                if k > 1 {
                    t.next()
                }
                let top = t.g.player(A).library.last().copied();
                t.act(x, 0, free());
                assert_eq!(t.g.player(A).library.first().copied(), top);
                if k < 3 {
                    assert_eq!(t.named(x, "LANDMARK"), k)
                }
            }
            flipped(&t);
            assert_eq!(t.tok("Treasure").len(), 3);
            t.next();
            t.produced(x, 0, None, 5, 1);
            let z = t.hand();
            t.auto(x, 0);
            assert_eq!(t.hand(), z + 1);
        }
        // Twists and Turns
        141 => {
            t.land();
            flipped(&t);
            t.produced(x, 0, None, 4, 1);
            t.act(x, 0, free());
            assert_eq!(t.hand(), 1);
        }
        // Ulrich of the Krallenhorde
        142 => {
            assert_eq!(t.stats(b), (6, 6));
            t.aim = O(d);
            t.next();
            flipped(&t);
            t.face(d, Graveyard, DRAKE);
        }
        // Ultimecia, Time Sorceress
        143 => {
            t.end();
            flipped(&t);
            assert_eq!(t.g.player(A).exile.len(), 8);
            t.phase(A, Step::Main1);
            assert_eq!(t.g.turn, 10);
            t.menace(x, db);
        }
        // Ultra Magnus, Tactician
        144 => {
            assert!(t.has(x, Haste));
            t.attack(&[x, b, m, t.own(BAL)]);
            assert!(t.has(b, Indestructible));
            front(&t);
            t.next();
            t.prefer = MEM;
            let id = t.find(A, Hand, MEM);
            t.attack(&[x]);
            assert!(t.tapped(t.face(id, Battlefield, MEM)));
            t.post();
            flipped(&t);
        }
        // Urabrask
        146 => {
            for _ in 0..3 {
                t.shock(P(B))
            }
            assert_eq!(t.life().1, 31);
            t.act(x, 0, free());
            flipped(&t);
            assert_eq!(t.life().1, 28);
            t.face(d, Graveyard, DRAKE);
            t.next();
            assert_eq!(t.tok("Treasure").len(), 3);
        }
        // Vance's Blasting Cannons
        147 => {
            t.shock(P(B));
            front(&t);
            t.shock(P(B));
            flipped(&t);
            t.produced(x, 0, None, 3, 1);
            t.act(x, 0, one(P(B)));
            assert_eq!(t.life().1, 33);
        }
        // Venat, Heart of Hydaelyn
        148 => {
            t.next();
            t.act(x, 0, one(O(f)));
            t.face(f, Exile, BAL);
            flipped(&t);
            t.aim = O(b);
            t.combat();
            assert!(t.plus(b) == 1 && t.has(b, Indestructible));
        }
        // Vincent Valentine
        149 => {
            t.shock(O(d));
            assert_eq!(t.plus(x), 2);
            t.next();
            t.attack(&[x]);
            flipped(&t);
            assert!(t.has(x, Lifelink) && t.has(x, Trample));
        }
        // Vorinclex
        151 => {
            assert_eq!(t.hand(), 2);
            assert!(t
                .g
                .player(A)
                .hand
                .iter()
                .all(|&j| t.g.obj(j).card.name == "Forest"));
            t.act(x, 0, free());
            flipped(&t);
            assert_eq!(t.g.player(A).library.len(), 18);
            t.aim = O(b);
            t.next();
            assert_eq!(t.plus(b), 7);
        }
        // Wedding Announcement
        153 => {
            for k in 1..=3 {
                if k > 1 {
                    t.next()
                }
                t.end();
                assert_eq!(t.tok("Human").len(), k)
            }
            flipped(&t);
            assert_eq!(t.stats(b), (3, 3));
        }
        // Westvale Abbey
        154 => {
            t.act(x, 0, free());
            assert_eq!(t.life().0, 39);
            assert_eq!(t.tok("Human").len(), 1);
            t.next();
            t.auto(x, 1);
            flipped(&t);
            assert!(!t.tapped(x) && t.has(x, Indestructible));
        }
        // Zenos yae Galvus
        155 => {
            let z = [f, d]
                .into_iter()
                .find(|&v| {
                    t.g.is_on_battlefield(v) && t.stats(v) == if v == f { (4, 4) } else { (2, 2) }
                })
                .unwrap();
            t.kill(z);
            flipped(&t);
            assert!(t.has(x, Flying));
        }
        // Avatar Aang
        10 => {
            t.shock(O(m));
            t.next();
            let size = t.hand();
            t.aim = O(d);
            t.spell("Aang, Swift Savior", vec![]);
            t.face(d, Exile, DRAKE);
            let y = t.own("Aang, Swift Savior");
            t.auto(y, 0);
            t.aim = O(t.own("Forest"));
            t.combat();
            front(&t);
            t.attack(&[x]);
            flipped(&t);
            assert_eq!(t.hand(), size + 3);
            t.post();
            let z = t.hand();
            let (a1, b1) = t.life();
            t.phase(B, Step::Upkeep);
            front(&t);
            assert_eq!(t.plus(x), 4);
            assert_eq!(t.life(), (a1 + 4, b1 - 4));
            assert_eq!(t.hand(), z + 4);
        }
        // Altar of the Wretched, Braided Net, Clay-Fired Bricks, Dire Flail, Eye of Ojer Taq, Idol of the Deep King, Inverted Iceberg, Jade Seedstones, Kaslem's Stonetree, Lodestone Needle, Master's Guide-Mural, Ore-Rich Stalactite, Oteclan Landmark, Paleontologist's Pick-Axe, Saheeli's Lattice, Spring-Loaded Sawblades, Sunbird Standard, Tetzin, Gnome Champion, The Enigma Jewel, Throne of the Grim Captain, Tithing Blade, Unstable Glyphbridge, Visage of Dread, Waterlogged Hulk
        4 | 16 | 22 | 31 | 44 | 58 | 59 | 62 | 70 | 77 | 79 | 92 | 93 | 94 | 106 | 121 | 125
        | 130 | 133 | 136 | 137 | 145 | 150 | 152 => {
            match i {
                4 => assert_eq!(t.hand(), 2),
                16 => {
                    assert_eq!(t.named(x, "NET"), 3);
                    t.act(x, 0, one(O(f)));
                    assert!(t.tapped(f));
                }
                22 => {
                    t.find(A, Hand, "Plains");
                    assert_eq!(t.life().0, 42)
                }
                31 => {
                    t.act(x, 0, one(O(b)));
                    assert_eq!(t.stats(b), (4, 2));
                }
                58 => {
                    assert_eq!(t.life().1, 38);
                    t.aim = O(b);
                }
                59 => assert_eq!((t.hand(), t.yard()), (1, 1)),
                62 => assert_eq!(t.plus(b), 3),
                77 => assert!(t.tapped(d) && t.named(d, "STUN") == 2),
                79 => assert_eq!(t.tok("Golem").len(), 1),
                94 => {
                    t.aim = O(b);
                    t.prefer = DRAKE;
                }
                133 => assert!(t.tapped(x)),
                137 => assert_eq!(t.g.player(B).graveyard.len(), 1),
                145 => {
                    t.face(f, Graveyard, BAL);
                }
                150 => assert_eq!(t.g.player(B).hand.len(), 1),
                152 => {
                    t.act(x, 0, free());
                    assert_eq!(t.yard(), 9);
                }
                _ => {}
            }
            let count = match i {
                44 | 150 => 2,
                92 | 133 | 136 => 4,
                130 => 6,
                _ => 1,
            };
            let index = usize::from(matches!(i, 4 | 16 | 31 | 94 | 136 | 152));
            let picks = match i {
                4 | 94 => vec![vec![t.find(A, Graveyard, DRAKE)]],
                62 => vec![vec![t.find(A, Graveyard, BAL)]],
                125 => vec![vec![b]],
                44 => vec![vec![b, m]],
                92 | 106 | 130 | 133 | 150 => vec![t
                    .g
                    .player(A)
                    .graveyard
                    .iter()
                    .copied()
                    .take(count)
                    .collect()],
                136 => {
                    t.g.player(A)
                        .graveyard
                        .iter()
                        .copied()
                        .map(|c| vec![c])
                        .collect()
                }
                70 => vec![vec![t.find(A, Graveyard, "Promising Vein")]],
                137 => vec![vec![b]],
                145 => vec![vec![t.find(A, Graveyard, MEM)]],
                152 => vec![vec![t.find(A, Graveyard, "Island")]],
                _ => vec![vec![m]],
            };
            let z = t.g.player(A).exile.len();
            if i == 44 {
                let mut mismatch = t.g.clone();
                let bad = Action::Activate {
                    source: x,
                    index,
                    choices: Choices {
                        cost_picks: vec![vec![b, t.own("Forest")]],
                        ..free()
                    },
                };
                assert!(mismatch.submit(A, bad).is_err(), "must share a card type");
                assert!(mismatch.is_on_battlefield(x) && mismatch.player(A).exile.len() == z);
            }
            if matches!(i, 4 | 92 | 94 | 106 | 125 | 133) {
                let lower = count - 1;
                let mut short = t.g.clone();
                let attempt = Action::Activate {
                    source: x,
                    index,
                    choices: Choices {
                        x: lower as u32,
                        cost_picks: vec![picks[0][..lower].to_vec()],
                        ..free()
                    },
                };
                assert!(
                    short.submit(A, attempt).is_err(),
                    "craft allowed too few materials"
                );
                assert!(short.is_on_battlefield(x) && short.player(A).exile.len() == z);
            }
            t.act(
                x,
                index,
                Choices {
                    x: if matches!(i, 92 | 133) {
                        4
                    } else {
                        u32::from(matches!(i, 4 | 94 | 106 | 125))
                    },
                    cost_picks: picks,
                    ..free()
                },
            );
            let y = flipped(&t);
            assert_eq!(t.g.player(A).exile.len(), z + count);
            match i {
                4 => {
                    assert_eq!(t.stats(y), (2, 2));
                    assert!(t.has(y, Flying));
                }
                16 => {
                    let k = t.hand();
                    t.act(y, 0, free());
                    assert_eq!(t.hand(), k + 1);
                    t.face(y, Library, n);
                }
                22 => {
                    assert_eq!(t.tok("Gnome").len(), 2);
                    assert_eq!(t.stats(b), (3, 3));
                }
                31 => {
                    t.act(y, 0, one(O(b)));
                    assert_eq!(t.stats(b), (5, 2));
                }
                44 => {
                    assert!(t.tapped(y));
                    t.next();
                    t.act(y, 0, free());
                    let hand = t.find(A, Hand, DRAKE);
                    let free_cast = t
                        .legal(hand)
                        .into_iter()
                        .find(|a| matches!(a,Action::Cast{choices,..} if choices.alt.is_some()))
                        .unwrap_or_else(|| {
                            panic!("no free cast {:?} {:?}", t.g.memory(y), t.legal(hand))
                        });
                    let before =
                        t.g.permanents_of(A)
                            .iter()
                            .filter(|&&id| t.tapped(id))
                            .count();
                    t.run(free_cast);
                    t.own(DRAKE);
                    assert_eq!(
                        t.g.permanents_of(A)
                            .iter()
                            .filter(|&&id| t.tapped(id))
                            .count(),
                        before
                    );
                    assert!(!t
                        .legal(t.find(A, Hand, DRAKE))
                        .iter()
                        .any(|a| matches!(a,Action::Cast{choices,..}if choices.alt.is_some())));
                }
                58 => {
                    assert_eq!(t.stats(b), (4, 2));
                    t.act(y, 0, one(O(b)));
                    assert_eq!(t.g.obj(y).attached_to, Some(b));
                }
                59 => {
                    t.next();
                    t.aim = O(f);
                    t.attack(&[y]);
                    assert!(t.tapped(f));
                }
                62 => assert_eq!(t.life().0, 44),
                70 => assert_eq!(t.stats(y), (5, 5)),
                77 => {
                    let k = t.hand();
                    t.act(y, 0, one(O(b)));
                    assert_eq!(t.hand(), k + 1);
                }
                79 => {
                    t.act(y, 0, free());
                    assert_eq!(t.tok("Golem").len(), 2);
                }
                92 => {
                    t.prefer = "Shock";
                    t.act(y, 0, free());
                    assert_eq!(t.life().1, 38);
                }
                93 => {
                    t.next();
                    t.aim = O(b);
                    t.attack(&[b, y]);
                    assert!(t.has(b, Flying));
                }
                94 => {
                    assert!(t.has(b, Flying));
                    t.act(y, 0, one(O(m)));
                    assert!(t.has(m, Flying) && !t.has(b, Flying));
                }
                106 => assert_eq!(t.stats(y).0, 6),
                121 => {
                    u = t.clone();
                    let targets: Vec<_> = (0..2)
                        .map(|_| u.g.create_card(A, db.get(MEM).unwrap(), Battlefield))
                        .collect();
                    u.act(
                        y,
                        0,
                        Choices {
                            cost_picks: vec![targets.clone()],
                            ..free()
                        },
                    );
                    assert!(targets.iter().all(|&z| u.tapped(z)));
                    assert_eq!(u.stats(y), (5, 5));
                    t.auto(y, 1);
                    assert_eq!(t.stats(y), (5, 5));
                }
                125 => {
                    assert_eq!(t.stats(y), (1, 1));
                    assert!(t.has(y, Haste));
                    t.produced(y, 0, None, 4, 1);
                }
                130 => {
                    assert_eq!(t.tok("Gnome").len(), 2);
                    t.next();
                    t.attack(&[y]);
                    assert_eq!(t.tok("Gnome").len(), 4);
                }
                133 => {
                    t.act(y, 0, one(P(B)));
                    assert_eq!(t.life().1, 38);
                }
                136 => {
                    assert!(t.has(y, Lifelink) && t.has(y, Hexproof));
                    t.resistant(y, db);
                    t.menace(y, db);
                    t.next();
                    t.attack(&[y]);
                    assert_eq!(t.g.player(B).graveyard.len(), 1);
                    assert_eq!(t.g.player(A).exile.len(), 3);
                }
                137 => {
                    t.next();
                    assert_eq!(t.life(), (41, 39));
                }
                145 => assert!(t.has(y, Flying)),
                150 => {
                    assert!(t.has(y, Menace));
                    t.menace(y, db);
                    assert_eq!(t.yard(), 2);
                    t.next();
                    t.attack(&[y]);
                    assert_eq!(t.yard(), 4);
                }
                152 => {
                    t.auto(y, 0);
                    assert!(t.has(y, Vigilance));
                    assert!(!t.g.can_block(f, y));
                }
                _ => unreachable!(),
            }
        }
        _ => panic!("unknown dusk fixture {i}"),
    }
}
