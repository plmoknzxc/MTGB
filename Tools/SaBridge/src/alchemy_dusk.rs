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
impl Test {
    fn lands(&self) -> usize {
        self.g
            .permanents_of(A)
            .iter()
            .filter(|&&x| {
                self.tapped(x)
                    && self
                        .g
                        .obj(x)
                        .card
                        .types
                        .has(mtg_engine::card::CardType::Land)
            })
            .count()
    }
    fn pay(&mut self, land: &str) {
        let id = self
            .g
            .permanents_of(A)
            .into_iter()
            .find(|&v| self.g.obj(v).card.name == land && !self.tapped(v))
            .unwrap();
        self.run(Action::ActivateMana {
            source: id,
            index: 0,
            color: None,
        });
    }
    fn ninjutsu(&mut self, h: ObjectId, b: ObjectId, n: &str, price: usize) -> ObjectId {
        self.phase(A, Step::DeclareBlockers);
        let old = self.lands();
        self.act(
            h,
            0,
            Choices {
                cost_picks: vec![vec![b]],
                ..free()
            },
        );
        let y = self.face(h, Battlefield, n);
        assert_eq!(self.lands(), old + price);
        assert!(
            self.tapped(y)
                && self
                    .g
                    .combat
                    .as_ref()
                    .unwrap()
                    .attackers
                    .contains(&(y, P(B)))
        );
        self.face(b, Hand, &self.g.obj(b).card.name);
        y
    }
    fn limit(&self, x: ObjectId) {
        assert!(!self
            .legal(x)
            .iter()
            .any(|a| matches!(a, Action::Activate { .. })))
    }
}
pub(super) fn check(g: Game, row: &Value, db: &mut mtg_engine::CardDb) {
    let i = row["dusk"].as_u64().unwrap();
    let n = row["name"].as_str().unwrap();
    assert_eq!(g.obj(g.player(A).hand[0]).card.name, n);
    let spec = serde_json::from_value(row["dusk_fixture"].clone()).unwrap();
    let g = mtg_engine::scenario::build(db, &spec).unwrap();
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
    t.aim = match i {
        1 | 43 => O(f),
        9 | 14 | 18 | 31 | 59 | 61 | 63 | 64 | 65 => O(b),
        30 | 47 | 53 => O(d),
        _ => P(B),
    };
    t.prefer = match i {
        3 => "Forest",
        27 | 34 | 49 | 57 | 70 => MEM,
        44 => "Chapel Geist",
        52 => "Mountain",
        55 => "Forest",
        75 => "Elite Vanguard",
        _ => "",
    };
    if matches!(i, 1 | 19 | 27) {
        let mut u = t.clone();
        u.phase(B, Step::Main1);
        u.until(|g| g.pending().player() == Some(A));
        u.spell(n, vec![]);
        u.own(n);
    }
    if i == 1 {
        t.shock(O(f));
        assert_eq!(t.g.obj(f).damage, 2);
    }
    if matches!(i, 61 | 64) {
        t.spell("Battlegrowth", vec![O(b)]);
        assert_eq!(t.plus(b), 1);
    }
    if i == 0 {
        // Two mixed-color payments and a same-size pool that cannot pay the hybrid.
        for third in ["Island", "Mountain", "Forest"] {
            let mut setup = row["dusk_fixture"].clone();
            setup["players"][0]["battlefield"] = serde_json::json!(["Island", "Mountain", third]);
            let mut v = t.clone();
            v.g = mtg_engine::scenario::build(db, &serde_json::from_value(setup).unwrap()).unwrap();
            let card = v.find(A, Hand, n);
            if third == "Forest" {
                assert!(v.g.submit(A, Action::cast(card, vec![])).is_err());
                assert_eq!(v.lands(), 0);
            } else {
                v.spell(n, vec![]);
                v.own(n);
                assert_eq!(v.lands(), 3);
            }
        }
    }
    let mut u = t.clone();
    let opt = Choices {
        kicked: matches!(i, 8 | 55),
        x: if i == 16 { 5 } else { 0 },
        ..free()
    };
    t.run(Action::Cast {
        card: h,
        choices: opt,
    });
    let x = t.face(h, Battlefield, n);
    assert!(t.g.is_creature(x));
    if matches!(i, 2 | 22 | 34 | 37) {
        t.menace(x, db);
    }
    if matches!(i, 7 | 13 | 14 | 25 | 46 | 65) {
        if i == 65 {
            u.attack(&[m, b]);
        } else {
            u.attack(&[b]);
        }
        let y = u.ninjutsu(
            h,
            if i == 65 { m } else { b },
            n,
            match i {
                7 | 46 => 1,
                13 | 65 => 3,
                _ => 2,
            },
        );
        assert_eq!(u.stats(y), t.stats(x));
        if i == 65 {
            assert_eq!(u.tok("Bear").len(), 1);
        }
    }
    match i {
        // A-Maelstrom Muse, A-Peerless Samurai
        0 | 22 => {
            t.next();
            t.attack(&[x]);
            t.post();
            let old = t.lands();
            t.spell("Divination", vec![]);
            assert_eq!(t.lands() - old, if i == 0 { 1 } else { 2 });
            let old = t.lands();
            t.spell("Divination", vec![]);
            assert_eq!(t.lands() - old, 3);
        }
        // A-Manticore
        1 => {
            t.face(f, Graveyard, BAL);
            assert!(t.g.is_on_battlefield(d));
        }
        // A-Masked Bandits, A-Rakish Revelers, A-Shattered Seraph, A-Spara's Adjudicators
        2 | 33 | 42 | 53 => {
            let l = u.own("Forest");
            u.act(h, 0, one(O(l)));
            let z = u.face(h, Exile, n);
            let (color, slot) = match i {
                2 => (mtg_engine::mana::Color::B, 2),
                33 => (mtg_engine::mana::Color::R, 3),
                _ => (mtg_engine::mana::Color::U, 1),
            };
            u.produced(l, 1, Some(color), slot, 1);
            u.next();
            u.produced(l, 1, Some(color), slot, 1);
            let a = u
                .legal(z)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            u.run(a);
            u.face(z, Battlefield, n);
            u.next();
            assert!(u
                .g
                .clone()
                .submit(
                    A,
                    Action::ActivateMana {
                        source: l,
                        index: 1,
                        color: Some(color)
                    }
                )
                .is_err());
            match i {
                2 => {
                    t.next();
                    t.attack(&[x]);
                    assert!(!t.tapped(x))
                }
                33 => assert_eq!(t.tok("Citizen").len(), 1),
                42 => assert_eq!(t.life().0, 43),
                _ => {
                    assert!(!t.g.can_block(d, b));
                    t.phase(B, Step::Main1);
                    assert!(!t.g.attack_candidates().contains(&d));
                    t.phase(A, Step::Main1);
                    assert!(t.g.can_block(d, b));
                }
            }
        }
        // A-Master of Winds
        3 => {
            assert_eq!((t.hand(), t.yard()), (2, 1));
            t.shock(P(B));
            assert_eq!(t.stats(x), (5, 1));
            t.next();
            assert_eq!(t.stats(x), (1, 5));
        }
        // A-Meria's Outrider
        4 => {
            assert_eq!(t.stats(x), (5, 5));
            assert_eq!(t.life().1, 35);
        }
        // A-Metropolis Angel
        5 => {
            u = t.clone();
            u.attack(&[b]);
            assert_eq!(u.hand(), 1);
            t.spell("Battlegrowth", vec![O(b)]);
            t.attack(&[b, m]);
            assert_eq!(t.hand(), 1);
        }
        // A-Mishra, Excavation Prodigy, A-Urza, Powerstone Prodigy
        6 | 70 => {
            t.next();
            let z = t.hand();
            let a = t.find(A, Hand, MEM);
            t.act(
                x,
                0,
                Choices {
                    discard: if i == 6 { vec![a] } else { vec![] },
                    ..free()
                },
            );
            assert_eq!(t.hand(), z);
            t.find(A, Graveyard, MEM);
            if i == 6 {
                assert_eq!(t.g.player(A).pool.count(3), 2)
            } else {
                assert_eq!(t.tok("Powerstone").len(), 1);
                assert!(t.tapped(t.tok("Powerstone")[0]));
            }
        }
        // A-Moon-Circuit Hacker
        7 => {
            let before = u.hand();
            u.prefer = "scry";
            u.post();
            assert_eq!(u.hand(), before + 1);
            u.find(A, Hand, "Shock");
            t.next();
            let k = t.hand();
            t.attack(&[x]);
            t.post();
            assert_eq!(t.hand(), k);
            assert_eq!(t.yard(), 1);
        }
        // A-Moss-Pit Skeleton
        8 => {
            assert_eq!(t.plus(x), 3);
            u.spell(n, vec![]);
            assert_eq!(u.plus(u.own(n)), 0);
            t.kill(x);
            t.spell("Battlegrowth", vec![O(b)]);
            t.face(x, Graveyard, n);
            t.end();
            t.face(x, Hand, n);
        }
        // A-Mr. Orfeo, the Boulder
        9 => {
            t.attack(&[b, m]);
            assert_eq!(t.stats(b), (4, 2));
            t.post();
            assert_eq!(t.life().1, 35);
            t.next();
            assert_eq!(t.stats(b), (2, 2));
        }
        // A-Nadu, Winged Wisdom
        10 => {
            let size = t.g.battlefield.len();
            for k in 1..=3 {
                t.spell("Giant Growth", vec![O(b)]);
                assert_eq!(t.g.battlefield.len(), size + 1);
                assert_eq!(t.hand(), 3 - k + usize::from(k >= 2));
            }
            t.find(A, Hand, DRAKE);
        }
        // A-Nael, Avizoa Aeronaut
        11 => {
            t.next();
            let z = t.hand();
            t.attack(&[x]);
            t.post();
            assert_eq!(t.hand(), z + 1);
        }
        // A-Narfi, Betrayer King
        12 => {
            assert_eq!(t.stats(t.own("Walking Corpse")), (3, 3));
            assert_eq!(t.stats(b), (2, 2));
            t.kill(x);
            assert_eq!(t.stats(t.own("Walking Corpse")), (2, 2));
            t.next();
            let id = t.find(A, Graveyard, n);
            t.act(id, 0, free());
            assert!(t.tapped(t.own(n)));
            assert_eq!(t.stats(t.own("Walking Corpse")), (3, 3));
        }
        // A-Nashi, Moon Sage's Scion
        13 => {
            u.post();
            let z = u.find(A, Exile, DRAKE);
            let other = u.find(B, Exile, "Forest");
            assert!(!u.legal(other).is_empty());
            let a = u
                .legal(z)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            u.run(a);
            u.own(DRAKE);
            assert_eq!(u.life().0, 37);
            assert!(u.legal(other).is_empty());
        }
        // A-Nezumi Prowler
        14 => {
            assert!(t.has(b, Deathtouch) && t.has(b, Lifelink));
            t.next();
            assert!(t.has(b, Deathtouch) && t.has(b, Lifelink));
        }
        // A-Ocelot Pride
        15 => {
            u = t.clone();
            u.end();
            assert!(u.tok("Cat").is_empty());
            t.spell("Revitalize", vec![]);
            t.end();
            assert_eq!(t.tok("Cat").len(), 2);
        }
        // A-Ochre Jelly
        16 => {
            assert_eq!(t.plus(x), 5);
            t.kill(x);
            assert!(t.tok("Ooze").is_empty());
            t.end();
            assert_eq!(t.tok("Ooze").len(), 1);
            assert_eq!(t.plus(t.tok("Ooze")[0]), 2);
        }
        // A-Omnath, Locus of Creation
        17 => {
            assert_eq!(t.hand(), 4);
            t.land();
            assert_eq!(t.life(), (44, 40));
            t.spell("Rampant Growth", vec![]);
            assert_eq!(t.g.player(A).pool.total(), 4);
            t.spell("Rampant Growth", vec![]);
            assert_eq!(t.life(), (44, 36));
        }
        // A-Oran-Rief Ooze
        18 => {
            assert_eq!(t.plus(b), 1);
            t.next();
            t.attack(&[x]);
            assert_eq!((t.plus(b), t.plus(m)), (2, 0));
        }
        // A-Orcish Bowmasters
        19 => {
            t.phase(B, Step::Main1);
            assert_eq!(t.life().1, 40);
            t.until(|g| g.pending().player() == Some(A));
            t.spell("Inspiration", vec![P(B)]);
            assert_eq!(t.life().1, 38);
            assert_eq!(t.plus(t.tok("Army")[0]), 2);
        }
        // A-Paragon of Modernity
        20 => {
            t.next();
            u = t.clone();
            for _ in 0..3 {
                u.pay("Forest");
            }
            u.act(x, 0, free());
            assert_eq!(u.stats(x), (3, 4));
            assert_eq!(u.plus(x), 0);
            u.next();
            assert_eq!(u.stats(x), (2, 3));
            for land in ["Plains", "Forest", "Mountain"] {
                t.pay(land)
            }
            t.act(x, 0, free());
            assert_eq!(t.plus(x), 1);
            t.next();
            assert_eq!(t.stats(x), (3, 4));
        }
        // A-Patrician Geist, A-Vega, the Watcher
        21 | 73 => {
            let z = t.hand();
            let y = t.find(A, Graveyard, "Think Twice");
            let old = t.lands();
            t.run(Action::Cast {
                card: y,
                choices: Choices {
                    flashback: true,
                    ..free()
                },
            });
            assert_eq!(t.hand(), z + if i == 21 { 1 } else { 2 });
            if i == 21 {
                assert_eq!(t.stats(t.own("Chapel Geist")), (3, 4));
                assert_eq!(t.lands() - old, 2);
            }
        }
        // A-Phantom Carriage
        23 => {
            t.find(A, Graveyard, "Think Twice");
            assert_eq!(t.yard(), 1);
        }
        // A-Phylath, World Sculptor
        24 => {
            let plants = t.tok("Plant");
            assert_eq!(plants.len(), 25);
            let y = plants[0];
            t.aim = O(y);
            t.land();
            assert_eq!(t.plus(y), 4);
            assert!(t.has(y, Trample));
            t.next();
            assert!(!t.has(y, Trample));
        }
        // A-Prosperous Thief
        25 => {
            u.post();
            assert_eq!(u.tok("Treasure").len(), 1);
        }

        // A-Pseudodragon Familiar
        26 => {
            t.act(x, 0, one(O(b)));
            assert!(t.has(b, Flying) && !t.g.can_block(f, b));
            t.next();
            assert!(!t.has(b, Flying));
        }
        // A-Psionic Snoop, A-Revel Ruiner
        27 | 34 => {
            assert_eq!(t.plus(x), 1);
            assert_eq!((t.hand(), t.yard()), (2, 1));
            t.find(A, Graveyard, MEM);
        }
        // A-Pyre-Sledge Arsonist
        28 => {
            t.next();
            for land in ["Evolving Wilds", "Terramorphic Expanse"] {
                t.auto(t.own(land), 0);
                t.find(A, Graveyard, land);
            }
            t.act(x, 0, one(P(B)));
            assert_eq!(t.life().1, 38);
        }
        // A-Queza, Augur of Agonies
        29 => {
            t.spell("Divination", vec![]);
            assert_eq!(t.life(), (42, 38));
        }
        // A-Radha's Firebrand
        30 => {
            t.next();
            t.act(x, 0, free());
            assert_eq!(t.lands(), 1);
            assert_eq!(t.stats(x), (5, 3));
            t.limit(x);
            t.attack(&[x]);
            assert!(!t.g.can_block(d, x) && t.g.can_block(f, x));
        }
        // A-Radha, Coalition Warlord
        31 => {
            assert_eq!(t.stats(b), (7, 7));
            t.next();
            assert_eq!(t.stats(b), (2, 2));
            t.attack(&[x]);
            assert_eq!(t.stats(b), (7, 7));
        }
        // A-Raiyuu, Storm's Edge
        32 => {
            t.next();
            t.attack(&[x]);
            assert!(!t.tapped(x));
            t.attack(&[x]);
            assert!(!t.tapped(x));
            t.post();
            assert_eq!(t.life().1, 40 - 2 * t.stats(x).0);
        }
        // A-Riveteers Initiate
        35 => {
            t.act(x, 0, free());
            assert!(t.has(x, Deathtouch));
            t.next();
            assert!(!t.has(x, Deathtouch));
        }
        // A-Rockslide Sorcerer
        36 => {
            t.shock(P(B));
            assert_eq!(t.life().1, 37);
        }
        // A-Rulik Mons, Warren Chief
        37 => {
            assert_eq!(t.g.battlefield.len(), u.g.battlefield.len() + 2);
            let y = *u.g.player(A).library.last().unwrap();
            assert!(t.tapped(t.face(y, Battlefield, "Forest")));
            t.next();
            t.attack(&[x]);
            assert_eq!(t.tok("Goblin").len(), 1);
        }
        // A-Satoru Umezawa
        38 => {
            t.attack(&[b]);
            let q = t.find(A, Hand, DRAKE);
            t.ninjutsu(q, b, DRAKE, 3);
            assert_eq!(t.hand(), 2);
            assert_eq!(t.g.player(A).library.len(), 23);
        }
        // A-Security Rhox
        39 => {
            assert_eq!(t.lands(), 4);
            assert!(!u
                .legal(h)
                .iter()
                .any(|a| matches!(a,Action::Cast{choices,..} if choices.alt.is_some())));
            for _ in 0..2 {
                u.spell("Sailor of Means", vec![])
            }
            assert_eq!(u.tok("Treasure").len(), 2);
            for (source, c) in u
                .tok("Treasure")
                .into_iter()
                .zip([mtg_engine::mana::Color::G, mtg_engine::mana::Color::R])
            {
                u.run(Action::ActivateMana {
                    source,
                    index: 0,
                    color: Some(c),
                });
            }
            let a = u
                .legal(h)
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..}if choices.alt.is_some()))
                .unwrap();
            let z = u.lands();
            u.run(a);
            u.own(n);
            assert_eq!(u.lands(), z);
            assert!(u.tok("Treasure").is_empty());
        }
        // A-Sepulcher Ghoul
        40 => {
            let (p, q) = t.stats(x);
            t.act(
                x,
                0,
                Choices {
                    sacrifice: vec![m],
                    ..free()
                },
            );
            t.face(m, Graveyard, MEM);
            assert_eq!(t.stats(x), (p + 2, q + 2));
            t.limit(x);
            t.next();
            assert_eq!(t.stats(x), (p, q));
        }
        // A-Sewer Crocodile
        41 => {
            let z = t.lands();
            t.act(x, 0, free());
            assert_eq!(t.lands(), z + 1);
            assert!(!t.g.can_block(d, x));
            t.next();
            assert!(t.g.can_block(d, x));
        }
        // A-Shessra, Death's Whisper
        43 => {
            t.attack(&[m]);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            assert!(t
                .g
                .clone()
                .submit(B, Action::DeclareBlockers { blocks: vec![] })
                .is_err());
            t.play(Action::DeclareBlockers {
                blocks: vec![(f, m)],
            });
            t.post();
            t.face(m, Graveyard, MEM);
            let z = t.hand();
            t.end();
            assert_eq!((t.hand(), t.life().0), (z + 1, 38));
        }
        // A-Shipwreck Sifters
        44 => {
            t.find(A, Graveyard, "Chapel Geist");
            assert_eq!(t.plus(x), 1);
        }
        // A-Sigardian Paladin
        45 => {
            assert!(!t.has(x, Lifelink));
            t.spell("Battlegrowth", vec![O(b)]);
            assert!(t.has(x, Lifelink) && t.has(x, Trample));
            t.act(x, 0, one(O(b)));
            assert!(t.has(b, Lifelink) && t.has(b, Trample));
            t.next();
            assert!(!t.has(x, Lifelink) && !t.has(b, Trample));
        }
        // A-Silver-Fur Master
        46 => {
            let y = t.own("Triton Shorestalker");
            assert_eq!(t.stats(y), (2, 2));
            t.attack(&[b]);
            let q = t.find(A, Hand, "A-Prosperous Thief");
            let z = t.ninjutsu(q, b, "A-Prosperous Thief", 1);
            assert_eq!(t.stats(z).0, t.g.obj(z).card.pt.unwrap().0 + 1);
        }
        // A-Sizzling Soloist
        47 => {
            t.spell(MEM, vec![]);
            assert!(!t.g.can_block(d, b) && t.g.can_block(f, b));
            t.aim = O(f);
            t.spell(MEM, vec![]);
            assert!(!t.g.can_block(f, b));
            t.phase(B, Step::Main1);
            assert!(t.g.must_attack(f) && !t.g.must_attack(d));
        }
        // A-Skemfar Avenger
        48 => {
            let z = t.hand();
            t.shock(O(t.own("Llanowar Elves")));
            assert_eq!((t.life().0, t.hand()), (39, z));
        }
        // A-Skull Skaab
        49 => {
            t.face(m, Graveyard, MEM);
            assert_eq!(t.tok("Zombie").len(), 1);
            assert_eq!(t.stats(t.tok("Zombie")[0]), (2, 2));
        }
        // A-Skyclave Shadowcat
        50 => {
            t.spell("Battlegrowth", vec![O(b)]);
            let z = t.hand();
            t.act(
                x,
                0,
                Choices {
                    sacrifice: vec![b],
                    ..free()
                },
            );
            t.face(b, Graveyard, BEAR);
            assert_eq!((t.plus(x), t.hand()), (1, z + 1));
        }
        // A-Social Climber
        51 => {
            assert_eq!(t.life().0, 40);
            for k in 1..=2 {
                t.spell(MEM, vec![]);
                assert_eq!(t.life().0, 40 + k);
            }
        }
        // A-Soul of Windgrace
        52 => {
            assert_eq!(t.yard(), 1);
            assert!(t.tapped(t.face(u.find(A, Graveyard, "Mountain"), Battlefield, "Mountain")));
            u = t.clone();
            u.next();
            u.prefer = "Swamp";
            u.attack(&[x]);
            assert_eq!(u.yard(), 0);
            for k in 0..3 {
                let land = t.find(A, Hand, "Forest");
                t.act(
                    x,
                    k,
                    Choices {
                        discard: vec![land],
                        ..free()
                    },
                );
                t.face(land, Graveyard, "Forest");
            }
            assert_eq!((t.life().0, t.hand()), (43, 1));
            assert!(t.tapped(x) && t.has(x, Indestructible));
        }
        // A-Speakeasy Server
        54 => assert_eq!(t.life().0, 43),
        // A-Sprouting Goblin
        55 => {
            u.spell(n, vec![]);
            assert_eq!(u.hand(), 0);
            t.find(A, Hand, "Forest");
            t.next();
            let l = t.own("Island");
            let z = t.hand();
            t.act(
                x,
                0,
                Choices {
                    sacrifice: vec![l],
                    ..free()
                },
            );
            t.face(l, Graveyard, "Island");
            assert_eq!(t.hand(), z + 1);
        }
        // A-Steadfast Unicorn
        56 => {
            t.act(x, 0, free());
            assert_eq!(t.stats(b), (3, 3));
            assert!(t.has(b, Vigilance));
            t.attack(&[b]);
            assert!(!t.tapped(b));
            t.phase(B, Step::Main1);
            t.until(|g| g.pending().player() == Some(A));
            assert!(t
                .g
                .clone()
                .submit(
                    A,
                    Action::Activate {
                        source: x,
                        index: 0,
                        choices: free()
                    }
                )
                .is_err());
        }
        // A-Stitched Assistant
        57 => {
            t.face(m, Graveyard, MEM);
            assert_eq!(t.hand(), 1);
        }
        // A-Sunbathing Rootwalla
        58 => {
            let (p, q) = t.stats(x);
            t.act(x, 0, free());
            assert_eq!(t.stats(x), (p + 5, q + 5));
            t.limit(x);
            t.next();
            assert_eq!(t.stats(x), (p, q));
        }
        // A-Symmetry Sage
        59 => {
            t.shock(P(B));
            assert_eq!(t.stats(b), (3, 2));
            t.next();
            assert_eq!(t.stats(b), (2, 2));
        }
        // A-Syndicate Infiltrator
        60 => {
            assert_eq!(t.stats(x), (5, 5));
            let mut setup = row["dusk_fixture"].clone();
            setup["players"][0]["graveyard"]
                .as_array_mut()
                .unwrap()
                .pop();
            u.g = mtg_engine::scenario::build(db, &serde_json::from_value(setup).unwrap()).unwrap();
            u.spell(n, vec![]);
            assert_eq!(u.stats(u.own(n)), (3, 3));
        }
        // A-Tanazir Quandrix
        61 => {
            assert_eq!(t.plus(b), 2);
            t.next();
            t.attack(&[x]);
            assert_eq!(t.stats(m), t.stats(x));
            t.next();
            assert_eq!(t.stats(m), (1, 1));
        }
        // A-Tatyova, Steward of Tides
        62 => {
            let target = t.own("Forest");
            t.aim = O(target);
            t.land();
            assert_eq!(t.stats(target), (4, 4));
            assert!(t.has(target, Flying) && t.has(target, Haste));
        }
        // A-Tenured Inkcaster
        63 => {
            assert_eq!(t.plus(b), 1);
            t.attack(&[b, m]);
            assert_eq!(t.life(), (41, 39));
        }
        // A-Thornmantle Striker
        64 => {
            assert_eq!(t.plus(b), 0);
            u.aim = O(f);
            u.play(Action::cast(h, vec![]));
            u.until(|g| matches!(g.pending(), Decision::PickOptions { .. }));
            u.run(Action::PickOptions { picks: vec![1] });
            assert_eq!(u.stats(f), (2, 2));
        }
        // A-Thousand-Faced Shadow
        65 => {
            let z = u.tok("Bear")[0];
            assert!(u.tapped(z) && u.g.combat.as_ref().unwrap().attackers.contains(&(z, P(B))));
            u.post();
            assert_eq!(u.life().1, 35);
            assert!(t.tok("Bear").is_empty());
        }
        // A-Thran Spider
        66 => {
            for p in [A, B] {
                let stones =
                    t.g.permanents_of(p)
                        .into_iter()
                        .filter(|&id| {
                            t.g.obj(id).token
                                && t.tapped(id)
                                && t.g.characteristics(id).types.has_subtype("Powerstone")
                        })
                        .count();
                assert_eq!(stones, 1);
            }
            t.prefer = "Shock";
            t.act(x, 0, free());
            t.find(A, Hand, "Shock");
            assert_eq!(t.hand(), 1);
        }
        // A-Tome Shredder
        67 => {
            let c = t.find(A, Graveyard, "Divination");
            t.act(
                x,
                0,
                Choices {
                    cost_picks: vec![vec![c]],
                    ..free()
                },
            );
            t.face(c, Exile, "Divination");
            assert_eq!(t.plus(x), 1);
            assert!(t.tapped(x));
        }
        // A-Triumphant Adventurer
        68 => {
            assert!(t.has(x, FirstStrike));
            t.phase(B, Step::Main1);
            assert!(!t.has(x, FirstStrike));
            t.phase(A, Step::Main1);
            t.prefer = "scry";
            let z = t.g.player(A).library.last().copied();
            t.attack(&[x]);
            assert_eq!(t.g.player(A).library.first().copied(), z);
        }
        // A-Umara Mystic
        69 => {
            let p = t.stats(x).0;
            t.shock(P(B));
            assert_eq!(t.stats(x).0, p + 2);
            t.attack(&[x]);
            t.post();
            assert_eq!(t.life().1, 36 - p);
            t.next();
            assert_eq!(t.stats(x).0, p);
        }
        // A-Uurg, Spawn of Turg
        71 => {
            assert_eq!(t.stats(x).0, 2);
            let land = t.own("Island");
            t.act(
                x,
                0,
                Choices {
                    sacrifice: vec![land],
                    ..free()
                },
            );
            t.face(land, Graveyard, "Island");
            assert_eq!((t.life().0, t.stats(x).0), (42, 3));
            t.prefer = "surveil";
            t.next();
            assert_eq!(t.yard(), 5);
            assert_eq!(t.stats(x).0, 4);
        }
        // A-Vampire Scrivener
        72 => {
            t.spell("Revitalize", vec![]);
            assert_eq!(t.plus(x), 1);
            t.spell("Sign in Blood", vec![P(A)]);
            assert_eq!(t.plus(x), 2);
        }
        // A-Vivi Ornitier
        74 => {
            t.next();
            t.shock(P(B));
            t.spell("Divination", vec![]);
            assert_eq!((t.plus(x), t.life().1), (2, 36));
            t.produced(x, 0, Some(mtg_engine::mana::Color::R), 3, 2);
            t.produced(x, 0, Some(mtg_engine::mana::Color::U), 1, 2);
        }
        // A-Winota, Joiner of Forces
        75 => {
            t.attack(&[b, m]);
            let v = t.own("Elite Vanguard");
            assert!(t.tapped(v) && t.has(v, Indestructible));
            assert!(t.g.combat.as_ref().unwrap().attackers.contains(&(v, P(B))));
            assert_eq!(t.g.player(A).library.len(), 24);
            t.next();
            assert!(!t.has(v, Indestructible));
        }
        // A-Zar Ojanen, Scion of Efrava
        76 => {
            assert_eq!((t.plus(b), t.plus(m), t.plus(x)), (1, 1, 1));
            t.next();
            t.attack(&[x]);
            assert_eq!((t.plus(b), t.plus(m), t.plus(x)), (2, 2, 1));
        }

        _ => panic!("pending {i}"),
    }
}
