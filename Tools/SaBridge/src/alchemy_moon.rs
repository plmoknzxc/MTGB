//! Resolve rebalanced spells, activated abilities, and alternate faces in real two-seat games.
use super::*;
use mtg_engine::{
    card::{CounterKind, Keyword},
    decision::Opt,
    CardDb, Choices, Event,
    Target::{Object as O, Player as P},
    Zone::{self, *},
};
const BEAR: &str = "Runeclaw Bear";
const BALOTH: &str = "Rumbling Baloth";
const ROCK: &str = "Memnite";
const DRAKE: &str = "Wind Drake";
const SHOCK: &str = "Shock";

fn quiet(g: &Game) -> bool {
    g.stack.is_empty()
        && g.cast_window().is_none()
        && matches!(g.pending(), Decision::Priority { .. })
}
fn one(target: Target) -> Choices {
    Choices::targets(vec![vec![target]])
}
fn moved(g: &Game, old: ObjectId, zone: Zone) -> ObjectId {
    let new = g.obj(old).moved_to.expect("no zone change");
    assert_eq!(
        g.obj(new).zone,
        zone,
        "{} wrong destination",
        g.obj(old).card.name
    );
    new
}
#[derive(Clone)]
struct Table {
    g: Game,
    aim: Target,
    prefer: &'static str,
    yes: bool,
}
impl Table {
    fn new(g: Game) -> Self {
        Self {
            g,
            aim: P(B),
            prefer: "",
            yes: true,
        }
    }
    #[track_caller]
    fn play(&mut self, a: Action) -> Vec<Event> {
        let who = self.g.pending().player().expect("unexpected end of game");
        self.g
            .submit(who, a.clone())
            .unwrap_or_else(|e| panic!("Rejected {a:?} at {:?}: {e:?}", self.g.pending()))
    }
    #[track_caller]
    fn until(&mut self, done: impl Fn(&Game) -> bool) {
        for _ in 0..350 {
            if done(&self.g) {
                return;
            }

            let a = match self.g.pending() {
                Decision::PickTargets { options, .. } if options.contains(&self.aim) => {
                    Action::PickTargets {
                        targets: vec![self.aim],
                    }
                }
                Decision::PickOptions { options, .. } if options == [Opt::Yes, Opt::No] => {
                    Action::yes(self.yes)
                }
                Decision::Arrange {
                    purpose: Purpose::Surveil,
                    cards,
                    ..
                } => Action::Arrange {
                    piles: vec![vec![], cards],
                },
                Decision::PickCards {
                    mut options,
                    purpose,
                    min,
                    max,
                    ..
                } => {
                    options.sort_by_key(|&id| self.name(id) != self.prefer);
                    let count = match purpose {
                        Purpose::Search | Purpose::Surveil | Purpose::Dig => max,
                        _ if !self.prefer.is_empty()
                            && options
                                .first()
                                .is_some_and(|&x| self.name(x) == self.prefer) =>
                        {
                            max
                        }
                        _ => min,
                    };
                    options.truncate(count);
                    Action::PickCards { cards: options }
                }
                _ => mtg_engine::scenario::default_answer(&self.g).unwrap().1,
            };
            self.play(a);
        }
        panic!(
            "Stalled at {:?} {:?} {:?}",
            self.g.active,
            self.g.step,
            self.g.pending()
        );
    }
    fn settle(&mut self) {
        self.until(quiet)
    }
    fn phase(&mut self, p: PlayerId, s: Step) {
        self.until(|g| g.active == p && g.step == s && quiet(g))
    }
    fn next(&mut self) {
        self.phase(B, Step::Main1);
        self.phase(A, Step::Main1)
    }
    fn run(&mut self, a: Action) {
        self.play(a);
        self.settle()
    }
    fn me(&mut self) {
        self.until(|g| quiet(g) && g.pending().player() == Some(A))
    }
    fn name(&self, id: ObjectId) -> &str {
        &self.g.obj(id).card.name
    }
    fn life(&self) -> (i32, i32) {
        (self.g.player(A).life, self.g.player(B).life)
    }
    fn hand(&self, p: PlayerId) -> usize {
        self.g.player(p).hand.len()
    }
    fn grave(&self, p: PlayerId) -> usize {
        self.g.player(p).graveyard.len()
    }
    fn deck(&self, p: PlayerId) -> usize {
        self.g.player(p).library.len()
    }
    fn tapped(&self) -> usize {
        self.g
            .permanents_of(A)
            .iter()
            .filter(|&&i| self.g.obj(i).tapped)
            .count()
    }
    fn stats(&self, id: ObjectId) -> (i32, i32) {
        let c = self.g.card_view(id);
        (c.power.unwrap(), c.toughness.unwrap())
    }
    fn kw(&self, id: ObjectId, k: Keyword) -> bool {
        self.g.card_view(id).keywords.contains(&k)
    }
    fn plus(&self, id: ObjectId) -> i32 {
        self.g
            .obj(id)
            .counters
            .get(&CounterKind::P1P1)
            .copied()
            .unwrap_or(0)
    }
    fn board(&self, p: PlayerId, n: &str) -> Vec<ObjectId> {
        self.g
            .permanents_of(p)
            .into_iter()
            .filter(|&i| self.name(i) == n)
            .collect()
    }
    #[track_caller]
    fn find(&self, p: PlayerId, n: &str, z: Zone) -> ObjectId {
        let pl = self.g.player(p);
        let zone = match z {
            Hand => &pl.hand,
            Graveyard => &pl.graveyard,
            Library => &pl.library,
            Exile => &pl.exile,
            Battlefield => &self.g.battlefield,
            _ => panic!(),
        };
        *zone
            .iter()
            .find(|&&i| self.name(i) == n && (z != Battlefield || self.g.obj(i).controller == p))
            .unwrap_or_else(|| panic!("Missing {n} in {z:?} of {p:?}"))
    }
    fn own(&self, n: &str) -> ObjectId {
        self.find(A, n, Battlefield)
    }
    fn foe(&self, n: &str) -> ObjectId {
        self.find(B, n, Battlefield)
    }
    fn card(&self, n: &str) -> ObjectId {
        self.find(A, n, Hand)
    }
    fn token(&self, p: PlayerId, sub: &str) -> Vec<ObjectId> {
        self.g
            .permanents_of(p)
            .into_iter()
            .filter(|&i| self.g.obj(i).token && self.g.characteristics(i).types.has_subtype(sub))
            .collect()
    }
    fn legal(&self, id: ObjectId) -> Vec<Action> {
        self.g.legal_actions_of_card(A, id)
    }
    fn activate(&mut self, src: ObjectId, c: Choices) {
        self.run(Action::Activate {
            source: src,
            index: 0,
            choices: c,
        })
    }
    fn attack(&mut self, ids: &[ObjectId]) {
        self.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
        self.run(Action::DeclareAttackers {
            attackers: ids.iter().map(|&i| (i, P(B))).collect(),
        });
        assert_eq!(self.g.step, Step::DeclareAttackers)
    }
    fn post(&mut self) {
        let turn = self.g.turn;
        self.phase(A, Step::Main2);
        assert_eq!(self.g.turn, turn)
    }
    #[track_caller]
    fn put_on_stack(&mut self, id: ObjectId, c: Choices) -> ObjectId {
        self.me();
        let targets = c.targets.clone();
        self.play(Action::Cast {
            card: id,
            choices: c,
        });
        let stack = moved(&self.g, id, Stack);
        let item = self
            .g
            .stack
            .iter()
            .find(|s| s.card == Some(stack))
            .expect("cast has no stack item");
        if !targets.is_empty() {
            assert_eq!(item.targets, targets)
        }
        stack
    }
    fn cast(&mut self, n: &str, c: Choices) {
        self.put_on_stack(self.card(n), c);
        self.settle();
    }
}

use mtg_engine::{card::CardType, decision::AltCast, DevOp};
const ELF: &str = "Llanowar Elves";
const WAR: &str = "Bramblewood Paragon";
const GROW: &str = "Giant Growth";
const F: &str = "Forest";
const LEGEND: &str = "Isamaru, Hound of Konda";
const DRAGON: &str = "Shivan Dragon";
const VAMP: &str = "Vampire Nighthawk";
fn d() -> Choices {
    Choices::default()
}
fn face(c: Choices) -> Choices {
    Choices { face: Some(0), ..c }
}
fn many(v: &[ObjectId]) -> Choices {
    Choices::targets(vec![v.iter().map(|&id| O(id)).collect()])
}
fn mode(j: usize, c: Choices) -> Choices {
    Choices {
        modes: vec![j],
        ..c
    }
}
impl Table {
    fn dev(&mut self, op: DevOp) {
        self.g.dev(op).unwrap();
        self.settle()
    }
    fn add(&mut self, db: &mut CardDb, n: &str, z: Zone) -> ObjectId {
        self.dev(DevOp::Put {
            owner: A,
            def: db.get(n).unwrap(),
            zone: z,
            count: 1,
            ready: true,
            bottom: false,
        });
        self.find(A, n, z)
    }
    fn act(&mut self, source: ObjectId, index: usize, choices: Choices) {
        self.run(Action::Activate {
            source,
            index,
            choices,
        })
    }
    fn auto(&mut self, source: ObjectId, index: usize) {
        let a = self
            .legal(source)
            .into_iter()
            .find(|a| matches!(a,Action::Activate{index:k,..} if *k==index))
            .unwrap_or_else(|| panic!("no legal activation {index} of {}", self.name(source)));
        self.run(a)
    }
    fn land(&mut self, n: &str) -> ObjectId {
        let card = self.card(n);
        self.run(Action::PlayLand { card, back: false });
        moved(&self.g, card, Battlefield)
    }
    fn perm(&mut self, n: &str) -> ObjectId {
        self.cast(n, d());
        self.own(n)
    }
    fn mana(&mut self, id: ObjectId, i: usize) {
        let a = self.g.legal_mana_actions(A, &|x| x == id);
        self.run(a[i].clone());
        assert!(self.g.obj(id).tapped)
    }
    fn count(&self, id: ObjectId) -> i32 {
        self.g.obj(id).counters.values().sum()
    }
    fn tok(&self, sub: &str, count: usize) -> ObjectId {
        let v = self.token(A, sub);
        assert_eq!(v.len(), count, "{sub}");
        v[0]
    }
    fn no(&self, id: ObjectId, c: Choices) {
        assert!(self
            .g
            .clone()
            .submit(
                A,
                Action::Cast {
                    card: id,
                    choices: c
                }
            )
            .is_err())
    }
    fn scry(&mut self, n: usize) {
        self.until(|g| {
            matches!(
                g.pending(),
                Decision::Arrange {
                    purpose: Purpose::Scry,
                    ..
                }
            )
        });
        let Decision::Arrange { cards, .. } = self.g.pending() else {
            unreachable!()
        };
        assert_eq!(cards.len(), n);
        self.run(Action::Arrange {
            piles: vec![vec![], cards],
        });
    }
    fn emblem(&mut self, id: ObjectId, index: usize) {
        self.dev(DevOp::Counters {
            card: id,
            kind: CounterKind::loyalty(),
            delta: 10,
        });
        self.auto(id, index)
    }
}
fn disturb(mut t: Table, i: u64, n: &str, back: &str, db: &mut CardDb) {
    let b = t.own(BEAR);
    let foe = t.foe(BALOTH);
    let deck = t.deck(A);
    let id = t.perm(n);
    match i {
        4 | 36 | 52 => {
            let mut a = t.clone();
            a.next();
            a.aim = O(foe);
            let h = a.hand(A);
            a.attack(&[id]);
            match i {
                4 => {
                    assert_eq!(a.stats(foe), (2, 4));
                    a.next();
                    assert_eq!(a.stats(foe), (4, 4))
                }
                36 => {
                    assert!(!a.g.can_block(foe, id));
                    let mut c = t.clone();
                    c.next();
                    c.attack(&[id, b]);
                    assert!(c.g.can_block(foe, id))
                }
                _ => {
                    a.post();
                    assert_eq!(a.hand(A), h + 1)
                }
            }
        }
        7 => {
            t.tok("Spirit", 1);
            t.cast("Holy Strength", one(O(id)));
            t.tok("Spirit", 2);
        }
        16 => {
            assert_eq!(t.deck(A), deck - 4);
            let mut c = t.clone();
            c.aim = O(foe);
            let x = c.add(db, "Think Twice", Graveyard);
            c.run(Action::Cast {
                card: x,
                choices: Choices {
                    flashback: true,
                    ..d()
                },
            });
            assert!(c.g.obj(foe).tapped)
        }
        18 => {
            assert!(t.kw(id, Keyword::Flying));
            t.next();
            t.attack(&[id]);
            t.post()
        }
        45 => assert!(t.kw(id, Keyword::Flying)),
        _ => unreachable!(),
    }
    if i != 18 {
        t.add(db, "Murder", Hand);
        t.cast("Murder", one(O(id)))
    }
    let gy = moved(&t.g, id, Graveyard);
    t.next();
    let spell = t.put_on_stack(gy, face(if i == 16 { d() } else { one(O(b)) }));
    assert_eq!(t.g.card_view(spell).name, back);
    t.settle();
    let x = moved(&t.g, spell, Battlefield);
    if i != 16 {
        assert_eq!(t.g.obj(x).attached_to, Some(b))
    }
    match i {
        4 => assert_eq!(t.stats(b), (0, 2)),
        7 => {
            t.tok("Spirit", 3);
            t.add(db, "Holy Strength", Hand);
            t.cast("Holy Strength", one(O(b)));
            t.tok("Spirit", 4);
        }
        16 => {
            assert_eq!(t.stats(x), (3, 1));
            assert!(t.kw(x, Keyword::Flying))
        }
        18 => {
            t.attack(&[b]);
            let s = t.tok("Spirit", 1);
            assert_eq!(t.stats(s), (4, 4));
            assert!(t.g.obj(s).tapped && t.kw(s, Keyword::Flying));
            t.post();
            assert_eq!(t.life().1, 10);
            assert!(t.token(A, "Spirit").is_empty())
        }
        36 => {
            assert_eq!(t.stats(b), (5, 2));
            t.attack(&[b]);
            assert!(!t.g.can_block(foe, b));
            t.post()
        }
        45 => {
            assert_eq!(t.stats(b), (3, 3));
            assert!(t.kw(b, Keyword::Flying))
        }
        52 => {
            assert_eq!(t.stats(b), (3, 3));
            let h = t.hand(A);
            t.attack(&[b]);
            t.post();
            assert_eq!(t.hand(A), h + 1)
        }
        _ => unreachable!(),
    }
    let kill = if i == 16 { "Murder" } else { "Disenchant" };
    t.add(db, kill, Hand);
    t.cast(kill, one(O(x)));
    moved(&t.g, x, Exile);
}
fn adventure(mut t: Table, i: u64, n: &str, back: &str, db: &mut CardDb) {
    let b = t.own(BEAR);
    let h = t.hand(A);
    let deck = t.deck(A);
    let c = match i {
        5 => one(O(b)),
        24 => {
            for noncreature in [false, true] {
                let mut a = t.clone();
                if noncreature {
                    let stone = a.add(db, "Mind Stone", Battlefield);
                    a.play(Action::Activate {
                        source: stone,
                        index: 0,
                        choices: d(),
                    });
                } else {
                    let elf = a.add(db, "Elvish Visionary", Hand);
                    a.put_on_stack(elf, d());
                }
                a.until(|g| {
                    g.stack.len() == 1
                        && g.stack[0].card.is_none()
                        && g.pending().player() == Some(A)
                });
                let c = a
                    .legal(a.card(n))
                    .into_iter()
                    .find(|x| matches!(x,Action::Cast{choices,..} if choices.face==Some(0)));
                assert_eq!(c.is_some(), noncreature);
                if let Some(act) = c {
                    a.run(act);
                    assert_eq!(a.deck(A), deck);
                    a.find(A, n, Exile);
                }
            }
            let x = t.add(db, "Ichor Wellspring", Hand);
            t.put_on_stack(x, d());
            t.until(|g| {
                g.stack.len() == 1 && g.stack[0].card.is_none() && g.pending().player() == Some(A)
            });
            let a = t
                .legal(t.card(n))
                .into_iter()
                .find_map(|a| {
                    if let Action::Cast { choices, .. } = a {
                        Some(choices)
                    } else {
                        None
                    }
                })
                .unwrap();
            a
        }
        _ => d(),
    };
    let card = t.card(n);
    t.play(Action::Cast {
        card,
        choices: face(c),
    });
    let spell = moved(&t.g, card, Stack);
    assert_eq!(t.g.card_view(spell).name, back);
    if i == 85 {
        t.scry(1)
    } else {
        t.settle()
    }
    let card = moved(&t.g, spell, Exile);
    match i {
        5 => assert!(t.kw(b, Keyword::Indestructible)),
        24 => assert_eq!(t.deck(A), deck),
        53 => {
            assert_eq!(t.deck(A) + 5, deck);
            assert_eq!(t.hand(A), h);
            assert_eq!(t.grave(A), 4);
            t.card(DRAKE);
        }
        85 => assert_eq!(t.hand(A), h),
        86 => {
            t.tok("Treasure", 1);
        }
        _ => unreachable!(),
    }
    let s = t.put_on_stack(card, d());
    t.settle();
    let x = moved(&t.g, s, Battlefield);
    if i == 53 {
        let mut c = t.clone();
        c.phase(A, Step::BeginCombat);
        assert!(c.legal(x).is_empty());
        t.prefer = DRAKE;
        t.auto(x, 0);
        assert!(t.g.obj(x).tapped);
        t.own(DRAKE);
        return;
    }
    assert!(t.kw(x, Keyword::Flying));
    if i == 5 {
        t.next();
        assert!(!t.kw(b, Keyword::Indestructible));
        t.aim = O(b);
        t.attack(&[x, b]);
        assert!(t.kw(b, Keyword::Flying));
        t.next();
        assert!(!t.kw(b, Keyword::Flying))
    }
    if i == 24 {
        assert!(t
            .g
            .card_view(x)
            .keywords
            .iter()
            .any(|k| matches!(k, Keyword::Ward(_))))
    }
}
pub(super) fn check(g: Game, row: &Value, db: &mut CardDb) {
    let i = row["moon"].as_u64().unwrap();
    let n = row["name"].as_str().unwrap();
    let mut t = Table::new(g);
    let hand = t.hand(A);
    let deck = t.deck(A);
    let grave = t.grave(A);
    let foe = t.foe(BALOTH);
    let drake = t.foe(DRAKE);
    let rock = t.foe(ROCK);
    let card = t.card(n);
    if matches!(i, 1 | 4 | 5 | 7 | 16 | 18 | 24 | 36 | 45 | 52 | 85 | 86) {
        let mut a = t.clone();
        let id = a.perm(n);
        if matches!(i, 1 | 18) {
            let mut legend = a.clone();
            legend.next();
            legend.add(db, n, Hand);
            legend.cast(n, d());
            assert_eq!(legend.board(A, n).len(), 1);
            legend.find(A, n, Graveyard);
        }
        a.next();
        a.attack(&[id]);
        assert_eq!(
            a.g.can_block(foe, id),
            !matches!(i, 5 | 18 | 24 | 36 | 45 | 85 | 86)
        );
        assert_eq!(a.g.can_block(drake, id), i != 36);
        a.post();
        assert!(a.life().1 < 20)
    }
    match i {
        4 | 7 | 16 | 18 | 36 | 45 | 52 => disturb(t, i, n, row["back"].as_str().unwrap(), db),
        5 | 24 | 53 | 85 | 86 => adventure(t, i, n, row["back"].as_str().unwrap(), db),
        0 | 62 => {
            for foretold in [false, true] {
                let mut a = t.clone();
                let mut c = if i == 0 {
                    d()
                } else {
                    one(O(a.find(A, if foretold { ELF } else { BEAR }, Graveyard)))
                };
                let x = if foretold {
                    a.auto(card, 0);
                    let x = moved(&a.g, card, Exile);
                    assert!(a.legal(x).is_empty());
                    a.next();
                    c.alt = Some(AltCast::Foretold);
                    x
                } else {
                    card
                };
                let s = a.put_on_stack(x, c);
                a.settle();
                if i == 0 {
                    moved(&a.g, s, Exile);
                    assert_eq!(a.token(A, "Bird").len(), if foretold { 2 } else { 0 });
                    let turn = a.g.turn;
                    a.until(|g| g.turn > turn && quiet(g));
                    assert_eq!(a.g.active, A)
                } else {
                    a.own(if foretold { ELF } else { BEAR });
                    assert_eq!(a.token(A, "Elf").len(), if foretold { 3 } else { 0 })
                }
            }
        }
        1 => {
            let mut a = t.clone();
            let x = t.perm(n);
            assert_eq!(t.stats(x), (3, 3));
            t.perm(ROCK);
            assert_eq!(t.stats(x), (2, 2));
            t.until(|g| {
                matches!(
                    g.pending(),
                    Decision::PickOptions {
                        purpose: Purpose::ChooseType,
                        ..
                    }
                )
            });
            let Decision::PickOptions { options, .. } = t.g.pending() else {
                unreachable!()
            };
            let j = options
                .iter()
                .position(|o| *o == Opt::CardType(CardType::Creature))
                .unwrap();
            t.run(Action::PickOptions { picks: vec![j] });
            assert_eq!(t.hand(A), 4);
            assert_eq!(t.stats(x), (5, 5));
            a.cast(n, face(d()));
            let x = a.own(n);
            assert!(a.kw(x, Keyword::Flying));
            a.next();
            a.attack(&[x]);
            a.scry(2);
            moved(&a.g, x, Hand);
            assert_eq!(a.life().1, 17)
        }
        44 => {
            let x = t.perm(n);
            assert_eq!(t.life().1, 19);
            t.next();
            let a = t.put_on_stack(t.card(BEAR), d());
            t.settle();
            assert_eq!(t.plus(moved(&t.g, a, Battlefield)), 1);
            let r = t.put_on_stack(t.card(ROCK), d());
            t.settle();
            assert_eq!(t.plus(moved(&t.g, r, Battlefield)), 0);
            t.next();
            let back = moved(&t.g, t.g.obj(x).moved_to.unwrap(), Battlefield);
            assert!(!t.kw(back, Keyword::Haste));
            assert_eq!(t.stats(back), (2, 2));
            t.cast(SHOCK, one(O(drake)));
            moved(&t.g, drake, Exile);
            t.next();
            t.attack(&[back]);
            assert!(t.g.can_block(foe, back));
            t.post();
            assert_eq!(t.life().1, 17)
        }
        8 => {
            t.no(card, one(O(t.foe("Island"))));
            t.cast(n, one(O(foe)));
            moved(&t.g, foe, Exile);
            assert_eq!(t.token(B, "Treasure").len(), 1);
            assert!(t.token(A, "Treasure").is_empty())
        }
        9 => {
            let b = t.own(BEAR);
            let w = t.foe("Craw Wurm");
            let mut a = t.clone();
            a.cast(n, mode(0, one(O(w))));
            assert_eq!(a.g.obj(w).damage, 4);
            let mut a = t.clone();
            a.cast(n, mode(1, d()));
            assert_eq!(a.stats(b), (3, 3));
            assert!(a.kw(b, Keyword::Trample));
            a.next();
            assert_eq!(a.stats(b), (2, 2));
            t.cast(n, mode(2, d()));
            t.tok("Citizen", 2);
        }
        11 => {
            t.cast(n, d());
            assert_eq!(t.hand(A), hand + 2);
            assert_eq!(t.deck(A), deck - 3);
            assert_eq!(t.deck(B), 20)
        }
        14 => {
            t.cast(n, Choices::targets(vec![vec![O(foe)], vec![P(B)]]));
            assert_eq!(t.stats(foe), (1, 1));
            assert_eq!(t.grave(B), 3);
            assert_eq!(t.life().0, 23);
            t.next();
            assert_eq!(t.stats(foe), (4, 4))
        }
        15 => {
            t.cast(n, d());
            assert_eq!(t.hand(A), hand + 1);
            assert_eq!(t.grave(A), grave + 3);
            assert_eq!(t.deck(A), deck - 4);
            assert_eq!(t.life().0, 18)
        }
        17 => {
            t.no(card, one(O(rock)));
            for high in [true, false] {
                let mut a = t.clone();
                let y = a.add(db, if high { "Air Elemental" } else { BALOTH }, Hand);
                let spell = a.put_on_stack(y, d());
                a.play(Action::Cast {
                    card,
                    choices: one(O(spell)),
                });
                a.prefer = SHOCK;
                a.settle();
                moved(&a.g, spell, Hand);
                assert_eq!(a.deck(A), deck - usize::from(!high));
            }
            for (id, learn) in [(foe, true), (t.foe("Craw Wurm"), false)] {
                let mut a = t.clone();
                a.put_on_stack(card, one(O(id)));
                a.until(|g| {
                    quiet(g)
                        || matches!(
                            g.pending(),
                            Decision::PickOptions {
                                purpose: Purpose::Learn,
                                ..
                            } | Decision::PickCards {
                                purpose: Purpose::Learn,
                                ..
                            }
                        )
                });
                assert_eq!(!quiet(&a.g), learn);
                a.prefer = SHOCK;
                a.settle();
                moved(&a.g, id, Hand);
                assert_eq!(a.deck(A), deck - usize::from(learn));
            }
        }
        20 => {
            let mut a = t.clone();
            a.yes = false;
            a.cast(n, d());
            assert_eq!(a.deck(A), deck);
            t.prefer = BEAR;
            t.cast(n, d());
            assert_eq!(t.deck(A), deck - 3);
            assert_eq!(t.hand(A), 2);
            assert_eq!(t.grave(A), grave + 2)
        }
        26 | 27 => {
            let w = t.foe("Craw Wurm");
            t.cast(n, one(O(w)));
            if i == 26 {
                assert_eq!(t.g.obj(w).damage, 4);
                assert!(t.g.obj(t.tok("Powerstone", 1)).tapped)
            } else {
                moved(&t.g, w, Graveyard);
            }
        }
        30 | 31 | 59 => {
            if i == 30 {
                let x = t.find(A, BEAR, Graveyard);
                t.cast(n, one(O(x)));
                moved(&t.g, x, Hand);
            } else if i == 31 {
                let x = *t.board(A, F).last().unwrap();
                t.cast(n, one(O(x)));
                assert_eq!(t.g.obj(t.own(n)).attached_to, Some(x));
                let a = t.g.legal_mana_actions(A, &|id| id == x);
                assert!(a.len() >= 2, "{a:?}");
                t.run(a.last().unwrap().clone());
                assert!(t.g.player(A).pool.counts().contains(&2));
            } else {
                t.cast(n, one(O(foe)));
                assert_eq!(t.g.obj(t.own(n)).attached_to, Some(foe));
                assert_eq!(t.stats(foe), (2, 2));
            }
            assert!(t.g.seat_markers(A).dungeon.is_some());
            if i == 59 {
                for _ in 0..4 {
                    if t.g.dungeons_completed(A) == 1 {
                        break;
                    }
                    t.next();
                    t.add(db, "Fates' Reversal", Hand);
                    t.cast("Fates' Reversal", many(&[]))
                }
                assert_eq!(t.g.dungeons_completed(A), 1);
                moved(&t.g, foe, Graveyard);
            }
        }
        33 => {
            t.put_on_stack(card, one(O(foe)));
            t.until(|g| matches!(g.pending(), Decision::PickNumber { .. }));
            let Decision::PickNumber { max, .. } = t.g.pending() else {
                unreachable!()
            };
            assert_eq!(max, 2);
            for n in [0, 1, 2] {
                let mut a = t.clone();
                a.run(Action::PickNumber { n });
                assert_eq!(a.g.obj(foe).damage, n);
                assert_eq!(a.g.player(A).counters.values().sum::<i32>(), 2 - n)
            }
        }
        35 => {
            let x = t.find(A, BEAR, Graveyard);
            t.phase(A, Step::BeginCombat);
            let mut a = t.clone();
            a.dev(DevOp::Remove {
                card: a.find(A, F, Graveyard),
            });
            a.no(card, one(O(x)));
            t.cast(n, one(O(x)));
            assert_eq!(t.plus(moved(&t.g, x, Battlefield)), 1)
        }
        39 => {
            t.no(card, many(&[foe, t.own(BEAR)]));
            t.cast(n, many(&[foe, drake]));
            assert_eq!(t.grave(B), 1);
            assert_eq!(t.board(B, BALOTH).len() + t.board(B, DRAKE).len(), 1);
            assert_eq!(t.foe(ROCK), rock)
        }
        43 => {
            let mut a = t.clone();
            a.dev(DevOp::Tap {
                card: drake,
                tapped: true,
            });
            a.cast(n, one(O(drake)));
            assert_eq!(a.tapped(), 3);
            let x = t.foe("Hill Giant");
            t.no(card, one(O(x)));
            t.dev(DevOp::Tap {
                card: x,
                tapped: true,
            });
            t.cast(n, one(O(x)));
            assert_eq!(t.tapped(), 1);
            moved(&t.g, x, Graveyard);
            assert_eq!(t.life().0, 22)
        }
        49 => {
            let mut a = t.clone();
            a.dev(DevOp::Remove { card: a.own(ELF) });
            a.cast(n, d());
            assert_eq!(a.deck(A), deck - 1);
            t.cast(n, d());
            assert_eq!(t.deck(A), deck - 2);
            assert_eq!(t.hand(A), hand + 1)
        }
        50 => {
            let x = t.own("Sol Ring");
            t.no(card, one(O(foe)));
            t.cast(n, one(O(x)));
            assert_eq!(t.stats(x), (4, 4));
            assert_eq!(t.deck(A), deck - 2);
            assert_eq!(t.grave(A), 1);
            assert_eq!(t.hand(A), hand)
        }
        54 | 60 => {
            t.phase(A, Step::BeginCombat);
            if i == 60 {
                t.no(card, one(O(drake)));
                t.post()
            }
            t.cast(n, one(O(drake)));
            assert_eq!(t.g.obj(t.own(n)).attached_to, Some(drake));
            if i == 54 {
                assert_eq!(t.stats(drake), (4, 4));
                t.cast(SHOCK, one(O(drake)));
            } else {
                let mut a = t.clone();
                a.next();
                a.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
                assert!(a
                    .g
                    .submit(A, Action::DeclareAttackers { attackers: vec![] })
                    .is_err())
            }
            t.cast(SHOCK, one(O(drake)));
            moved(&t.g, drake, Graveyard);
            if i == 54 {
                t.tok("Treasure", 2);
            } else {
                assert_eq!(t.deck(A), deck - 2)
            }
        }
        61 => {
            let mut a = t.clone();
            let w = t.foe("Craw Wurm");
            t.cast(n, mode(0, one(O(w))));
            moved(&t.g, w, Graveyard);
            a.cast(n, mode(1, one(O(rock))));
            moved(&a.g, rock, Graveyard);
        }
        65 => {
            for kicked in [false, true] {
                let mut a = t.clone();
                let old = a.g.battlefield.clone();
                a.cast(n, Choices { kicked, ..d() });
                assert_eq!(a.deck(A), deck - 1);
                assert_eq!(a.token(A, "Soldier").len(), if kicked { 2 } else { 0 });
                assert_eq!(a.tapped(), 5 - 1 + usize::from(kicked));
                assert_eq!(
                    a.g.battlefield
                        .iter()
                        .filter(|&&id| !old.contains(&id) && a.g.obj(id).tapped)
                        .count(),
                    1
                )
            }
        }
        71 => {
            let ids = t.g.player(A).graveyard[..5].to_vec();
            t.no(card, many(&[t.find(A, SHOCK, Graveyard)]));
            t.put_on_stack(card, many(&ids));
            t.until(|g| {
                matches!(
                    g.pending(),
                    Decision::PickCards {
                        purpose: Purpose::SeparatePiles,
                        ..
                    }
                )
            });
            let Decision::PickCards { options: cards, .. } = t.g.pending() else {
                unreachable!()
            };
            assert_eq!(cards.len(), 5);
            t.play(Action::PickCards {
                cards: cards[..2].to_vec(),
            });
            assert_eq!(t.g.pending().player(), Some(B));
            t.settle();
            assert!([2, 3].contains(&t.hand(A)));
            assert_eq!(t.grave(A) + t.hand(A), grave + 1);
            assert!(t.g.player(A).exile.is_empty())
        }
        72 => {
            let x = t.own(ROCK);
            t.no(
                card,
                Choices {
                    sacrifice: vec![t.own(BEAR)],
                    ..d()
                },
            );
            t.put_on_stack(
                card,
                Choices {
                    sacrifice: vec![x],
                    ..d()
                },
            );
            moved(&t.g, x, Graveyard);
            t.settle();
            assert_eq!(t.hand(A), hand);
            t.tok("Powerstone", 2);
            assert!(t
                .token(A, "Powerstone")
                .iter()
                .all(|&id| t.g.obj(id).tapped))
        }
        79 => {
            let mut a = t.clone();
            a.dev(DevOp::Remove {
                card: a.find(A, F, Graveyard),
            });
            a.cast(n, one(O(foe)));
            assert_eq!(a.g.obj(foe).damage, 2);
            let w = t.foe("Craw Wurm");
            t.cast(n, one(O(w)));
            assert_eq!(t.g.obj(w).damage, 4)
        }
        80 => {
            let mut a = t.clone();
            a.cast(
                n,
                Choices {
                    modes: vec![0, 1],
                    ..d()
                },
            );
            a.tok("Powerstone", 2);
            assert_eq!(a.stats(foe), (1, 4));
            assert_eq!(a.stats(a.own(BEAR)), (2, 2));
            a.next();
            assert_eq!(a.stats(foe), (4, 4));
            t.put_on_stack(
                card,
                Choices {
                    modes: vec![2, 3],
                    ..d()
                },
            );
            t.scry(2);
            assert_eq!(t.hand(A), hand);
            let x = t.tok("Construct", 1);
            assert!(t.g.obj(x).tapped);
            assert_eq!(t.stats(x), (2, 2))
        }
        82 => {
            t.prefer = BEAR;
            t.cast(n, d());
            t.card(BEAR);
            t.tok("Citizen", 2);
            assert_eq!(t.deck(A), deck - 1)
        }
        84 => {
            let mut a = t.clone();
            a.cast(n, mode(0, one(O(foe))));
            moved(&a.g, foe, Library);
            let b = t.own(BEAR);
            t.cast(n, mode(1, one(O(b))));
            assert_eq!(t.stats(b), (3, 2));
            t.attack(&[b]);
            assert!(!t.g.can_block(foe, b));
            t.next();
            assert_eq!(t.stats(b), (2, 2))
        }

        3 | 6 | 21 | 28 | 37 | 67 | 77 => {
            let x = t.land(n);
            assert_eq!(t.g.obj(x).tapped, matches!(i, 6 | 67));
            if t.g.obj(x).tapped {
                t.next()
            }
            let mut a = t.clone();
            a.mana(x, 0);
            assert_eq!(a.g.player(A).pool.total(), 1);
            if i != 77 {
                assert_eq!(
                    a.g.player(A)
                        .pool
                        .count(if matches!(i, 6 | 67) { 4 } else { 5 }),
                    1
                )
            }
            match i {
                3 => {
                    for id in t.g.permanents_of(A) {
                        if id != x {
                            t.dev(DevOp::Tap {
                                card: id,
                                tapped: true,
                            })
                        }
                    }
                    t.run(Action::ActivateMana {
                        source: x,
                        index: 1,
                        color: Some(mtg_engine::mana::Color::W),
                    });
                    assert_eq!(t.g.player(A).pool.free_counts(), [0; 6]);
                    let v = t.add(db, "Mardu Woe-Reaper", Hand);
                    let pick = Choices {
                        pool_picks: Some(vec![0]),
                        ..d()
                    };
                    t.no(t.card("Elite Vanguard"), pick.clone());
                    t.run(Action::Cast {
                        card: v,
                        choices: pick,
                    });
                    assert_eq!(t.g.player(A).pool.total(), 0);
                    t.own("Mardu Woe-Reaper");
                }
                6 | 21 | 67 => {
                    let mut a = t.clone();
                    a.phase(A, Step::BeginCombat);
                    assert!(!a
                        .legal(x)
                        .iter()
                        .any(|k| matches!(k, Action::Activate { .. })));
                    if i == 21 {
                        let y = t.own(LEGEND);
                        t.auto(x, 0);
                        assert!(t.g.obj(x).tapped && t.g.obj(y).tapped);
                        assert!(t.g.seat_markers(A).dungeon.is_some())
                    } else if i == 6 {
                        let b = t.own(BEAR);
                        let r = t.own(ROCK);
                        let mut a = t.clone();
                        a.activate(x, one(O(b)));
                        assert_eq!(a.plus(b), 2);
                        t.activate(x, many(&[b, r]));
                        moved(&t.g, x, Graveyard);
                        for id in [b, r] {
                            assert_eq!(t.plus(id), 1);
                            assert!(t.kw(id, Keyword::Lifelink) && t.kw(id, Keyword::Vigilance))
                        }
                        t.next();
                        assert!(!t.kw(b, Keyword::Lifelink));
                        assert_eq!(t.plus(b), 1)
                    } else {
                        t.activate(x, one(O(foe)));
                        moved(&t.g, x, Graveyard);
                        assert_eq!(t.stats(foe), (2, 2));
                        t.tok("Elf", 2);
                        t.next();
                        assert_eq!(t.stats(foe), (4, 4))
                    }
                }
                28 => {
                    let mut a = t.clone();
                    for id in a.board(A, "Snow-Covered Island") {
                        a.dev(DevOp::Tap {
                            card: id,
                            tapped: true,
                        })
                    }
                    assert!(!a
                        .legal(x)
                        .iter()
                        .any(|k| matches!(k, Action::Activate { .. })));
                    t.auto(x, 0);
                    assert_eq!(t.stats(x), (3, 3));
                    assert!(t.kw(x, Keyword::Vigilance));
                    assert!(t.kw(x, Keyword::Changeling));
                    t.next();
                    assert!(!t.g.is_creature(x))
                }
                37 => {
                    let mut a = t.clone();
                    a.run(Action::ActivateMana {
                        source: x,
                        index: 1,
                        color: Some(mtg_engine::mana::Color::U),
                    });
                    assert_eq!(a.g.player(A).pool.count(1), 1);
                    assert_eq!(a.tapped(), 2);
                    t.auto(x, 0);
                    assert!(t.g.obj(t.tok("Powerstone", 1)).tapped);
                    assert_eq!(t.tapped(), 5)
                }
                77 => {
                    assert_eq!(a.life().0, 19);
                    assert_eq!(a.g.player(A).pool.count(5), 0);
                    assert!(["Plains", "Island", "Swamp", "Mountain", "Forest"]
                        .iter()
                        .any(|s| a.g.characteristics(x).types.has_subtype(s)))
                }
                _ => unreachable!(),
            }
        }
        2 | 12 | 23 | 34 | 40 | 58 => {
            let x = t.perm(n);
            let b = t.own(if i == 2 { WAR } else { BEAR });
            let mut a = t.clone();
            let k = a.tapped();
            a.activate(x, one(O(b)));
            assert_eq!(a.g.obj(x).attached_to, Some(b));
            assert_eq!(
                a.tapped() - k,
                match i {
                    23 => 3,
                    34 => 1,
                    _ => 2,
                }
            );
            match i {
                2 => {
                    assert!(!a.kw(b, Keyword::FirstStrike));
                    t.attack(&[b]);
                    assert_eq!(t.g.obj(x).attached_to, Some(b));
                    assert_eq!(t.stats(b), (4, 4));
                    assert!(t.kw(b, Keyword::FirstStrike));
                    t.post();
                    assert!(!t.kw(b, Keyword::FirstStrike))
                }
                12 => {
                    assert!(a.kw(b, Keyword::Haste));
                    t.cast(ROCK, d());
                    let y = t.tok("Monk", 1);
                    assert_eq!(t.g.obj(x).attached_to, Some(y));
                    assert!(t.kw(y, Keyword::Haste));
                    t.cast(SHOCK, one(P(B)));
                    assert_eq!(t.stats(y), (2, 2));
                    t.tok("Monk", 1);
                }
                23 => {
                    let y = t.tok("Elf", 1);
                    assert_eq!(t.g.obj(x).attached_to, Some(y));
                    assert_eq!(t.stats(y), (2, 3));
                    assert!(t.kw(y, Keyword::Reach));
                    assert_eq!(a.stats(b), (3, 4));
                }
                34 => {
                    a.attack(&[b]);
                    a.scry(1);
                    assert_eq!(a.deck(A), deck - 1);
                    assert_eq!(a.hand(A), hand)
                }
                40 => assert_eq!(a.stats(b), (4, 2)),
                58 => {
                    assert_eq!(a.stats(b), (5, 5));
                    assert!(a
                        .g
                        .card_view(b)
                        .keywords
                        .iter()
                        .any(|k| matches!(k, Keyword::Ward(_))))
                }
                _ => unreachable!(),
            }
        }
        10 | 25 => {
            let x = t.perm(n);
            assert!(!t.g.is_creature(x));
            let b = t.own(BEAR);
            if i == 10 {
                assert!(t
                    .g
                    .clone()
                    .submit(
                        A,
                        Action::Activate {
                            source: x,
                            index: 1,
                            choices: Choices {
                                tap: vec![b],
                                ..d()
                            }
                        }
                    )
                    .is_err());
                let mut a = t.clone();
                let y = a.own(BALOTH);
                a.act(
                    x,
                    1,
                    Choices {
                        tap: vec![y],
                        ..d()
                    },
                );
                assert!(a.g.obj(y).tapped);
                assert_eq!(a.stats(x), (7, 7));
                t.cast("Strike It Rich", d());
                let treasure = t.tok("Treasure", 1);
                t.activate(
                    x,
                    Choices {
                        sacrifice: vec![treasure],
                        ..d()
                    },
                );
                assert!(t.token(A, "Treasure").is_empty());
                assert_eq!(t.stats(x), (7, 7))
            } else {
                let cat = t.tok("Cat", 1);
                t.next();
                t.activate(
                    x,
                    Choices {
                        tap: vec![cat],
                        ..d()
                    },
                );
                assert_eq!(t.stats(x), (4, 4));
                assert!(t.g.obj(cat).tapped);
                t.aim = O(cat);
                t.attack(&[x]);
                t.tok("Cat", 2);
            }
            t.next();
            assert!(!t.g.is_creature(x))
        }
        41 | 47 => {
            let x = t.perm(n);
            t.run(Action::ActivateMana {
                source: x,
                index: 0,
                color: Some(mtg_engine::mana::Color::R),
            });
            assert_eq!(t.g.player(A).pool.count(3), 1);
            let dragon = t.card(DRAGON);
            let s = t.put_on_stack(
                dragon,
                Choices {
                    pool_picks: Some(vec![0]),
                    ..d()
                },
            );
            if i == 47 {
                t.scry(2)
            } else {
                t.settle()
            }
            let y = moved(&t.g, s, Battlefield);
            assert_eq!(t.plus(y), i32::from(i == 41));
            assert_eq!(t.kw(y, Keyword::Hexproof), i == 41);
            t.next();
            assert!(!t.kw(y, Keyword::Hexproof))
        }
        46 => {
            let x = t.perm(n);
            let mut a = t.clone();
            a.mana(x, 0);
            assert_eq!(a.g.player(A).pool.total(), 1);
            let y = *t.g.player(A).library.last().unwrap();
            assert_eq!(t.name(y), F);
            t.auto(x, 0);
            let z = moved(&t.g, y, Battlefield);
            assert!(t.g.obj(z).tapped);
            assert_eq!(t.deck(A), deck - 1)
        }
        56 | 57 => {
            let x = t.perm(n);
            let old = t.g.battlefield.clone();
            let mut a = t.clone();
            t.auto(x, 0);
            moved(&t.g, x, Graveyard);
            assert_eq!(t.hand(A), hand);
            assert_eq!(t.deck(A), deck - if i == 56 { 2 } else { 1 });
            if i == 56 {
                assert!(t
                    .g
                    .battlefield
                    .iter()
                    .any(|&id| !old.contains(&id) && t.g.obj(id).tapped))
            } else {
                a.act(x, 1, one(O(foe)));
                moved(&a.g, x, Graveyard);
                moved(&a.g, foe, Graveyard);
            }
        }
        70 => {
            let x = t.perm(n);
            assert!(t.g.legal_mana_actions(A, &|id| id == x).is_empty());
            t.cast(SHOCK, one(P(B)));
            assert_eq!(t.count(x), 1);
            let mut a = t.clone();
            a.mana(x, 0);
            assert_eq!(a.count(x), 0);
            assert_eq!(a.g.player(A).pool.count(5), 1);
            t.cast(GROW, one(O(t.own(BEAR))));
            assert_eq!(t.count(x), 2);
            t.auto(x, 0);
            assert_eq!(t.count(x), 0);
            assert_eq!(t.deck(A), deck - 1)
        }
        73 => {
            let x = t.perm(n);
            let y = t.tok("Treasure", 2);
            t.play(Action::Activate {
                source: x,
                index: 0,
                choices: Choices {
                    sacrifice: vec![y],
                    ..d()
                },
            });
            t.scry(1);
            t.tok("Treasure", 1);
            t.tok("Citizen", 1);
        }

        22 | 42 | 51 | 55 | 63 | 64 | 69 | 74 | 78 => {
            let mut front = t.clone();
            let x = t.perm(n);
            let mut a = t.clone();
            let mut k = t.clone();
            let loyalty = t.count(x);
            assert!(loyalty >= 3);
            match i {
                22 => {
                    t.auto(x, 0);
                    assert!(t.g.seat_markers(A).dungeon.is_some());
                    assert_eq!(t.count(x), loyalty + 1);
                    a.prefer = LEGEND;
                    a.auto(x, 1);
                    a.card(LEGEND);
                    assert_eq!(a.life().0, 23);
                    assert_eq!(a.deck(A), deck - 1);
                    let b = k.own(BEAR);
                    k.emblem(x, 2);
                    assert!(k.kw(b, Keyword::Trample) && k.kw(b, Keyword::Haste));
                    for _ in 0..5 {
                        if k.g.dungeons_completed(A) > 0 {
                            break;
                        }
                        k.next();
                        k.auto(x, 0)
                    }
                    assert_eq!(k.g.dungeons_completed(A), 1);
                    assert_eq!(k.stats(b), (4 + k.plus(b), 4 + k.plus(b)))
                }
                42 => {
                    t.auto(x, 0);
                    assert!(t.g.obj(t.tok("Powerstone", 1)).tapped);
                    a.play(Action::Activate {
                        source: x,
                        index: 1,
                        choices: d(),
                    });
                    a.until(|g| matches!(g.pending(), Decision::PickNumber { .. }) || quiet(g));
                    assert!(!quiet(&a.g));
                    let before = a.tapped();
                    a.run(Action::PickNumber { n: 3 });
                    assert_eq!(a.hand(A), hand);
                    assert_eq!(a.tapped(), before + 3);
                    k.emblem(x, 2);
                    let y = k.g.objects.iter().find(|o| o.zone == Command).unwrap().id;
                    let r = k.own(ROCK);
                    k.activate(
                        y,
                        Choices {
                            cost_picks: vec![vec![r]],
                            ..one(P(B))
                        },
                    );
                    assert!(k.g.obj(r).tapped);
                    assert_eq!(k.life().1, 19)
                }
                51 => {
                    let y = t.tok("Hamster", 1);
                    assert_eq!(t.name(y), "Boo");
                    t.activate(x, one(O(y)));
                    assert_eq!(t.plus(y), 3);
                    t.next();
                    assert_eq!(t.tok("Hamster", 1), y);
                    let h = t.hand(A);
                    t.prefer = "Boo";
                    t.auto(x, 1);
                    assert_eq!(t.hand(A), h + 4);
                    assert_eq!(t.life().1, 16);
                    assert!(t.token(A, "Hamster").is_empty());
                    t.next();
                    assert_ne!(t.tok("Hamster", 1), y)
                }
                55 => {
                    t.prefer = "Bonesplitter";
                    t.auto(x, 0);
                    let y = t.tok("Kor", 1);
                    assert_eq!(t.g.obj(t.own("Bonesplitter")).attached_to, Some(y));
                    a.prefer = WAR;
                    a.auto(x, 1);
                    a.card(WAR);
                    a.card("Bonesplitter");
                    assert_eq!(a.deck(A), deck - 2);
                    let w = k.foe("Craw Wurm");
                    k.act(x, 2, one(O(w)));
                    assert_eq!(k.g.obj(w).damage, 4)
                }
                63 => {
                    t.auto(x, 0);
                    assert_eq!(t.life().1, 19);
                    a.next();
                    let j = a.tapped();
                    a.cast("Divination", d());
                    assert_eq!(a.tapped(), j + 2);
                    a.auto(x, 0);
                    assert_eq!(a.life().1, 17);
                    k.emblem(x, 1);
                    k.cast(SHOCK, one(P(B)));
                    assert_eq!(k.life().1, 16);
                    front.cast(n, face(d()));
                    let y = front.own(n);
                    assert_eq!(front.g.card_view(y).name, row["back"].as_str().unwrap());
                    let mut a = front.clone();
                    let mut k = front.clone();
                    front.activate(y, one(O(foe)));
                    assert_eq!(front.stats(foe), (0, 2));
                    front.next();
                    assert_eq!(front.stats(foe), (4, 4));
                    a.auto(y, 1);
                    assert_eq!(a.deck(A), deck - 2);
                    let j = a.tapped();
                    a.cast("Divination", d());
                    assert_eq!(a.tapped(), j + 2);
                    k.dev(DevOp::Counters {
                        card: y,
                        kind: CounterKind::loyalty(),
                        delta: 3,
                    });
                    let b = k.own(BEAR);
                    k.act(y, 2, many(&[foe, drake, b]));
                    for z in [foe, drake, b] {
                        moved(&k.g, z, Exile);
                    }
                    assert_eq!(k.token(B, "Elemental").len(), 2);
                    assert_eq!(k.stats(k.tok("Elemental", 1)), (4, 4))
                }
                64 => {
                    t.play(Action::Activate {
                        source: x,
                        index: 0,
                        choices: d(),
                    });
                    t.scry(2);
                    assert_eq!(t.deck(A), deck - 1);
                    a.auto(x, 1);
                    let y = a.tok("Thopter", 2);
                    assert!(a.kw(y, Keyword::Flying) && a.kw(y, Keyword::Haste));
                    a.next();
                    assert!(!a.kw(y, Keyword::Haste));
                    k.emblem(x, 2);
                    assert_eq!(k.stats(k.own(ROCK)), (2, 2));
                    k.add(db, "Mind Stone", Hand);
                    let j = k.tapped();
                    k.perm("Mind Stone");
                    assert_eq!(k.tapped(), j + 1)
                }
                69 => {
                    let v = t.own(VAMP);
                    let mut b = t.clone();
                    let bear = b.own(BEAR);
                    b.activate(x, one(O(bear)));
                    assert!(b.kw(bear, Keyword::Deathtouch) && b.kw(bear, Keyword::Lifelink));
                    assert_eq!(b.plus(bear), 0);
                    b.next();
                    assert!(!b.kw(bear, Keyword::Deathtouch));
                    t.activate(x, one(O(v)));
                    assert_eq!(t.plus(v), 1);
                    a.prefer = VAMP;
                    a.auto(x, 1);
                    moved(&a.g, v, Graveyard);
                    assert_eq!(a.life(), (23, 17));
                    k.prefer = "Sengir Vampire";
                    k.add(db, "Butcher of Malakir", Hand);
                    k.auto(x, 2);
                    k.own("Sengir Vampire");
                    k.card("Butcher of Malakir");
                }
                74 => {
                    let shock = t.find(B, SHOCK, Hand);
                    t.play(Action::Pass);
                    assert_eq!(t.g.pending().player(), Some(B));
                    assert!(t.g.legal_actions_of_card(B, shock).is_empty());
                    t.phase(A, Step::Main2);
                    t.auto(x, 0);
                    t.phase(A, Step::End);
                    t.cast("Divination", d());
                    assert_eq!(t.deck(A), deck - 2);
                    t.phase(B, Step::Main1);
                    assert!(!t.g.legal_actions_of_card(B, shock).is_empty());
                    a.act(x, 1, one(O(foe)));
                    moved(&a.g, foe, Hand);
                    assert_eq!(a.deck(A), deck - 1)
                }
                78 => {
                    let y = t.own(ELF);
                    t.run(Action::ActivateMana {
                        source: y,
                        index: 1,
                        color: None,
                    });
                    assert_eq!(t.g.player(A).pool.count(2), 1);
                    t.activate(x, one(O(y)));
                    assert_eq!(t.plus(y), 2);
                    assert!(!t.g.obj(y).tapped && t.kw(y, Keyword::Deathtouch));
                    a.auto(x, 1);
                    a.tok("Elf", 1);
                    k.emblem(x, 2);
                    let s = k.put_on_stack(k.card(ELF), d());
                    k.settle();
                    assert_eq!(k.deck(A), deck - 2);
                    assert!(k.kw(moved(&k.g, s, Battlefield), Keyword::Haste))
                }
                _ => unreachable!(),
            }
        }

        13 => {
            t.perm(n);
            t.scry(1);
            assert_eq!(t.life().0, 22);
            assert_eq!(t.deck(A), deck);
            t.next();
            t.phase(A, Step::End);
            assert_eq!(t.life().0, 22);
            assert_eq!(t.deck(A), deck - 2)
        }
        19 | 68 | 83 => {
            if i == 68 {
                t.prefer = ROCK
            }
            let x = t.perm(n);
            let b = t.own(BEAR);
            t.aim = O(b);
            let mut off = t.clone();
            off.phase(A, Step::BeginCombat);
            assert!(off.legal(x).is_empty());
            if i == 19 {
                t.land(F);
                assert_eq!(t.life().0, 21);
                assert!(t.legal(t.card("Plains")).is_empty())
            }
            if i == 68 {
                assert_eq!(t.deck(A), deck - 2);
                assert_eq!(t.grave(A), 2);
                assert!(t.g.legal_mana_actions(A, &|id| id == b).is_empty())
            }
            for lv in [2, 3] {
                assert_eq!(t.g.obj(x).form.class_level, lv - 1);
                let j = t.tapped();
                let action = t
                    .legal(x)
                    .into_iter()
                    .find(|a| matches!(a, Action::Activate { .. }))
                    .unwrap();
                t.play(action);
                assert_eq!(t.g.obj(x).form.class_level, lv - 1);
                assert_eq!(t.tapped() - j, if i == 68 && lv == 2 { 2 } else { 3 });
                t.settle();
                assert_eq!(t.g.obj(x).form.class_level, lv);
                if lv == 2 {
                    match i {
                        19 => {
                            let y = t.land("Plains");
                            t.aim = O(y);
                            assert_eq!(t.life().0, 22);
                            assert!(t.legal(t.card("Island")).is_empty())
                        }
                        68 => {
                            let mut a = t.clone();
                            a.mana(b, 0);
                            assert_eq!(a.g.player(A).pool.total(), 1);
                            assert_eq!(a.g.player(A).pool.free_counts(), [0; 6])
                        }
                        _ => {
                            assert_eq!(t.deck(A), deck - 2);
                            assert_eq!(t.plus(b), 0)
                        }
                    }
                }
            }
            assert!(t.legal(x).is_empty());
            match i {
                19 => {
                    let O(y) = t.aim else { unreachable!() };
                    assert_eq!(t.stats(y), (17, 17));
                    assert!(t.kw(y, Keyword::Haste));
                    t.next();
                    t.land("Island");
                    assert_eq!(t.stats(y), (18, 18))
                }
                68 => {
                    t.cast(SHOCK, one(P(B)));
                    assert_eq!(t.life().1, 17);
                    t.cast(GROW, one(O(b)));
                    assert_eq!(t.life().1, 15)
                }
                _ => {
                    t.next();
                    assert_eq!(t.plus(b), 1);
                    t.cast("Divination", d());
                    assert_eq!(t.plus(b), 3);
                    for _ in 0..6 {
                        t.add(db, F, Hand);
                    }
                    let count = t.hand(A);
                    assert!(count > 7);
                    t.phase(B, Step::Main1);
                    assert_eq!(t.hand(A), count)
                }
            }
        }
        29 => {
            let b = t.own(BEAR);
            t.aim = O(b);
            let x = t.perm(n);
            assert_eq!(t.plus(b), 1);
            t.next();
            assert_eq!(t.plus(b), 2);
            let w = t.foe("Craw Wurm");
            t.aim = P(B);
            t.next();
            moved(&t.g, w, Exile);
            moved(&t.g, x, Graveyard);
            assert_eq!(t.foe(BALOTH), foe)
        }
        32 => {
            t.perm(n);
            assert_eq!(t.tapped(), 5);
            let mut a = t.clone();
            a.phase(B, Step::Main1);
            a.play(Action::Pass);
            assert_eq!(a.g.pending().player(), Some(A));
            assert!(a.legal(a.card(SHOCK)).is_empty());
            let y = t.card(BALOTH);
            let act = t
                .legal(y)
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..}if choices.alt.is_some()))
                .unwrap();
            t.run(act);
            assert_eq!(t.tapped(), 5);
            assert_eq!(t.board(A, BALOTH).len(), 2);
            t.no(t.card(SHOCK), one(P(B)))
        }
        38 => {
            t.prefer = ELF;
            let x = t.perm(n);
            assert_eq!(t.deck(A), deck - 5);
            assert_eq!(t.grave(A), 4);
            assert_eq!(t.board(A, ELF).len(), 2);
            t.next();
            for y in t.board(A, ELF) {
                assert_eq!(t.plus(y), 1)
            }
            assert_eq!(t.plus(t.own(BEAR)), 0);
            t.next();
            moved(&t.g, x, Graveyard);
            t.aim = O(foe);
            t.attack(&[t.own(ELF)]);
            assert_eq!(t.stats(foe), (3, 3));
            t.next();
            assert_eq!(t.stats(foe), (4, 4))
        }
        48 => {
            let b = t.own(BEAR);
            t.perm(n);
            let mut a = t.clone();
            let start = t.tapped();
            t.aim = O(b);
            t.cast(GROW, one(O(b)));
            assert_eq!(t.stats(b), (8, 8));
            assert_eq!(t.tapped() - start, 2);
            a.cast(SHOCK, one(P(B)));
            assert_eq!(a.life().1, 18)
        }
        66 => {
            let b = t.own(BEAR);
            t.aim = O(b);
            t.perm(n);
            let mut a = t.clone();
            a.dev(DevOp::Remove {
                card: a.find(A, BEAR, Graveyard),
            });
            a.phase(A, Step::BeginCombat);
            assert_eq!(a.plus(b), 0);
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.grave(A), 4);
            assert_eq!(t.plus(b), 1);
            assert!(t.kw(b, Keyword::Deathtouch));
            t.next();
            assert!(!t.kw(b, Keyword::Deathtouch))
        }
        75 => {
            let mut a = t.clone();
            a.perm(n);
            assert_eq!(a.life(), (20, 20));
            t.cast(n, Choices { x: 2, ..d() });
            assert_eq!(t.grave(A), 2);
            assert_eq!(t.grave(B), 2);
            assert_eq!(t.life(), (20, 18));
            assert_eq!(t.stats(foe), (2, 2));
            t.next();
            assert_eq!(t.stats(foe), (4, 4))
        }
        76 => {
            let x = t.perm(n);
            assert!(t.kw(x, Keyword::Indestructible));
            let s = t.add(db, SHOCK, Hand);
            t.no(s, one(P(A)));
            let j = t.tapped();
            t.auto(x, 0);
            assert_eq!(t.tapped(), j + 2);
            assert_eq!(t.count(x), 1);
            assert_eq!(t.deck(A), deck - 1);
            t.next();
            assert_eq!(t.life().0, 19);
            t.cast(SHOCK, one(P(A)));
            assert_eq!(t.life().0, 17);
            t.auto(x, 0);
            assert_eq!(t.count(x), 2);
            assert_eq!(t.deck(A), deck - 4)
        }
        81 => {
            let mut a = t.clone();
            a.add(db, F, Library);
            a.perm(n);
            a.next();
            let f = a.find(A, F, Exile);
            let x = a.find(A, SHOCK, Exile);
            a.run(Action::PlayLand {
                card: f,
                back: false,
            });
            assert!(a.legal(x).is_empty());
            a.phase(A, Step::End);
            a.tok("Powerstone", 1);
            let mut c = t.clone();
            c.perm(n);
            c.perm(ROCK);
            c.phase(A, Step::End);
            c.tok("Powerstone", 1);
            t.perm(n);
            t.phase(A, Step::End);
            assert!(t.g.obj(t.tok("Powerstone", 1)).tapped);
            t.next();
            assert_eq!(t.g.player(A).exile.len(), 2);
            let s = t.find(A, SHOCK, Exile);
            let g = t.find(A, GROW, Exile);
            assert!(!t.legal(g).is_empty());
            t.run(t.legal(s)[0].clone());
            assert!(t.legal(g).is_empty());
            t.phase(A, Step::End);
            t.tok("Powerstone", 1);
            t.next();
            assert!(t.legal(g).is_empty())
        }

        _ => panic!("missing {n}"),
    }
}
