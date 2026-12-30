//! Exercise both physical components in every meld pair and follow them through zone changes.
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
const F: &str = "Forest";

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
    modes: Vec<usize>,
    fallback: Option<Target>,
}
impl Table {
    fn new(g: Game) -> Self {
        Self {
            g,
            aim: P(B),
            prefer: "",
            yes: true,
            modes: vec![],
            fallback: None,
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
                Decision::PickTargets { options, .. }
                    if self.fallback.is_some_and(|id| options.contains(&id)) =>
                {
                    Action::PickTargets {
                        targets: vec![self.fallback.unwrap()],
                    }
                }
                Decision::PickOptions {
                    purpose: Purpose::TriggerMode,
                    options,
                    ..
                } if !self.modes.is_empty() => Action::PickOptions {
                    picks: self
                        .modes
                        .iter()
                        .map(|&n| options.iter().position(|o| *o == Opt::Mode(n)).unwrap())
                        .collect(),
                },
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

use mtg_engine::DevOp;
fn d() -> Choices {
    Choices::default()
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
}
fn split(t: &Table, x: ObjectId, p: ObjectId, s: ObjectId, db: &mut CardDb) {
    let p0 = t.g.obj(p).moved_to.unwrap();
    let s0 = t.g.obj(s).moved_to.unwrap();
    assert_eq!(t.g.obj(x).moved_from, Some(p0));
    assert_eq!(t.g.obj(p0).moved_from, Some(p));
    assert_eq!(t.g.obj(s0).moved_from, Some(s));
    for (spell, zone) in [
        ("Disperse", Hand),
        ("Utter End", Exile),
        ("Vindicate", Graveyard),
    ] {
        let mut a = t.clone();
        a.phase(A, Step::Main2);
        a.add(db, spell, Hand);
        let foe = a.foe(BALOTH);
        if t.name(p).starts_with("Vanille,") {
            let b = a.add(db, BEAR, Graveyard);
            a.aim = O(foe);
            a.fallback = Some(O(b));
        }
        a.cast(spell, one(O(x)));
        let main = moved(&a.g, x, zone);
        let other = a.find(A, t.name(s), zone);
        assert_eq!(a.g.obj(other).moved_from, Some(s0));
        for (id, initial) in [(main, p), (other, s)] {
            assert_eq!(a.g.card_view(id).name, t.name(initial));
            assert!(!a.g.shows_back(id));
            assert_eq!(a.g.obj(id).owner, A);
            assert_eq!(a.g.mana_value_of(id), t.g.mana_value_of(initial));
            assert!(a.g.merged_cards(id).is_empty());
        }
        if t.name(p).starts_with("Vanille,") && zone == Graveyard {
            moved(&a.g, foe, Graveyard);
            assert_eq!(a.board(A, BEAR).len(), 2)
        } else {
            assert_eq!(a.foe(BALOTH), foe)
        }
    }
}
fn multiple(t: &Table, p: ObjectId, s: ObjectId, db: &mut CardDb) {
    let mut a = t.clone();
    let name = t.name(s);
    a.add(db, name, Battlefield);
    let extra = *a.board(A, name).iter().find(|&&v| v != s).unwrap();
    let index = 1;
    a.play(Action::Activate {
        source: p,
        index,
        choices: d(),
    });
    a.until(|g| {
        matches!(
            g.pending(),
            Decision::PickCards {
                purpose: Purpose::ChooseCard,
                ..
            }
        )
    });
    let Decision::PickCards {
        options, min, max, ..
    } = a.g.pending()
    else {
        unreachable!()
    };
    assert_eq!((min, max), (1, 1));
    assert_eq!(options.len(), 2);
    assert!(options.contains(&extra) && options.contains(&s));
    let not_mate = a.own(BEAR);
    assert!(a
        .g
        .clone()
        .submit(
            A,
            Action::PickCards {
                cards: vec![not_mate]
            }
        )
        .is_err());
    a.run(Action::PickCards { cards: vec![extra] });
    assert_eq!(a.own(name), s);
    assert!(a.g.shows_back(a.own(t.name(p))));
    assert!(a.g.obj(extra).moved_to.is_some());
    let mut a = t.clone();
    a.dev(DevOp::Remove { card: s });
    a.dev(DevOp::Token {
        owner: A,
        def: db.get(name).unwrap(),
        count: 1,
    });
    let token = a.own(name);
    assert!(a.g.obj(token).token);
    a.auto(p, index);
    moved(&a.g, p, Exile);
    assert!(a.board(A, t.name(p)).is_empty() && a.board(A, name).is_empty());
    assert!(a.g.player(A).exile.iter().all(|&id| !a.g.obj(id).token));
    let mut a = t.clone();
    a.dev(DevOp::Remove { card: s });
    a.dev(DevOp::Put {
        owner: B,
        def: db.get(name).unwrap(),
        zone: Battlefield,
        count: 1,
        ready: true,
        bottom: false,
    });
    let theirs = a.foe(name);
    a.add(db, "Act of Treason", Hand);
    a.cast("Act of Treason", one(O(theirs)));
    assert_eq!(a.own(name), theirs);
    a.auto(p, index);
    assert_eq!(a.own(t.name(p)), p);
    assert_eq!(a.own(name), theirs);
    let mut a = t.clone();
    a.add(db, t.name(p), Battlefield);
    let copy = *a.board(A, t.name(p)).iter().find(|&&x| x != p).unwrap();
    a.play(Action::Activate {
        source: copy,
        index,
        choices: d(),
    });
    let mut gone = a.clone();
    let bounce = gone.add_during_stack(db, "Boomerang");
    gone.play(Action::Cast {
        card: bounce,
        choices: one(O(copy)),
    });
    gone.settle();
    assert_eq!(gone.own(t.name(p)), p);
    assert_eq!(gone.own(name), s);
    moved(&gone.g, copy, Hand);
    a.settle();
    assert!(a
        .g
        .shows_back(a.g.obj(a.g.obj(copy).moved_to.unwrap()).moved_to.unwrap()));
    assert_eq!(a.g.obj(p).zone, Battlefield);
}
impl Table {
    fn add_during_stack(&mut self, db: &mut CardDb, n: &str) -> ObjectId {
        self.g
            .dev(DevOp::Put {
                owner: A,
                def: db.get(n).unwrap(),
                zone: Hand,
                count: 1,
                ready: true,
                bottom: false,
            })
            .unwrap();
        self.card(n)
    }
}
fn menace(mut a: Table, x: ObjectId) {
    a.attack(&[x]);
    a.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
    let first = a.foe(BALOTH);
    let other = a.foe(DRAKE);
    assert!(a
        .g
        .clone()
        .submit(
            B,
            Action::DeclareBlockers {
                blocks: vec![(first, x)]
            }
        )
        .is_err());
    a.play(Action::DeclareBlockers {
        blocks: vec![(first, x), (other, x)],
    });
}
pub(super) fn check(g: Game, row: &Value, db: &mut CardDb) {
    let mut t = Table::new(g);
    let n = row["name"].as_str().unwrap();
    let i = row["meld"].as_u64().unwrap();
    let main = row["primary"].as_str().unwrap();
    let mate = row["secondary"].as_str().unwrap();
    let old = t.clone();
    let deck = t.deck(A);
    let hand = t.hand(A);
    let foe = t.foe(BALOTH);
    let b = t.own(BEAR);
    if i == 1 {
        t.aim = O(t.find(A, "Elite Vanguard", Graveyard))
    }
    if i == 7 {
        t.aim = O(t.find(A, BEAR, Graveyard))
    }
    if i == 13 {
        t.prefer = BEAR
    }
    let id = if i == 0 || i == 5 {
        t.land(n)
    } else {
        t.perm(n)
    };
    let p = t.own(main);
    let s = t.own(mate);
    let mut a = t.clone();
    use Keyword::*;
    if !matches!(i, 0 | 5 | 10) {
        let mut solo = t.clone();
        solo.dev(DevOp::Remove {
            card: if id == p { s } else { p },
        });
        solo.next();
        let mut fight = solo.clone();
        fight.attack(&[id]);
        assert_eq!(fight.g.can_block(foe, id), !matches!(i, 1 | 3));
        fight.post();
        assert!(fight.life().1 < 40);
        if matches!(i, 1 | 2 | 3 | 8 | 11 | 12 | 13) {
            solo.add(db, n, Battlefield);
            assert_eq!(solo.board(A, n).len(), 1);
            solo.find(A, n, Graveyard);
        }
    }
    match i {
        0 => {
            assert!(!a.g.obj(id).tapped);
            a.mana(id, 0);
            assert_eq!(a.g.player(A).pool.count(4), 1);
            let mut no = old.clone();
            no.dev(DevOp::Remove { card: p });
            let land = no.land(n);
            assert!(no.g.obj(land).tapped);
            t.auto(id, 0);
            assert_eq!(t.stats(t.tok("Bear", 1)), (2, 2));
            assert_eq!(t.deck(A), deck - 3);
            assert_eq!(t.life().0, 42)
        }
        1 => {
            assert!(t.kw(id, Flying) && t.kw(id, Vigilance));
            t.own("Elite Vanguard");
            t.find(A, BEAR, Graveyard);
            assert_eq!(t.grave(A), 1)
        }
        2 => {
            for pass in 0..2 {
                let x = a.find(A, "Think Twice", Graveyard);
                a.run(Action::Cast {
                    card: x,
                    choices: Choices {
                        flashback: true,
                        ..d()
                    },
                });
                assert_eq!(a.life().0, 39);
                assert_eq!(a.deck(A), deck - 2 - pass)
            }
        }
        3 => {
            assert!(t.kw(id, Flying) && t.kw(id, FirstStrike) && t.kw(id, Lifelink));
            a.dev(DevOp::Remove { card: s });
            a.next();
            a.attack(&[id]);
            a.post();
            assert_eq!(a.life(), (44, 36))
        }
        4 => {
            a.dev(DevOp::Remove { card: s });
            a.phase(A, Step::BeginCombat);
            assert_eq!(a.own(n), id);
            assert_eq!(a.stats(id), (2, 1))
        }
        5 => {
            a.mana(id, 0);
            assert_eq!(a.g.player(A).pool.count(5), 1);
            let mut a = t.clone();
            a.activate(id, one(O(b)));
            assert!(a.kw(b, Haste));
            a.next();
            assert!(!a.kw(b, Haste));
            multiple(&t, p, s, db)
        }
        6 => {
            a.next();
            a.attack(&[id]);
            a.tok("Human", 2);
            a.post();
            assert_eq!(a.life().1, 36)
        }
        7 => {
            assert_eq!(t.hand(A), hand);
            t.card(BEAR);
            t.find(A, BALOTH, Graveyard);
        }
        8 => {
            a.next();
            a.attack(&[id, b]);
            assert_eq!(a.life(), (42, 38));
            assert_eq!(a.own(n), id)
        }
        9 => {
            assert!(t.kw(id, DoubleStrike));
            assert_eq!(t.deck(A), deck);
            a.add(db, "Murder", Hand);
            a.cast("Murder", one(O(id)));
            let gy = moved(&a.g, id, Graveyard);
            a.auto(gy, 0);
            let y = moved(&a.g, gy, Battlefield);
            assert!(a.kw(y, Haste));
            assert_eq!(a.hand(A), 3);
            assert_eq!(a.deck(A), deck - 3);
            a.phase(A, Step::End);
            moved(&a.g, y, Exile);
        }
        10 => {
            assert_eq!(t.deck(A), deck - 2);
            a.mana(id, 0);
            assert_eq!(a.g.player(A).pool.count(5), 2);
            assert_eq!(a.g.player(A).pool.free_counts(), [0; 6]);
            let mut c = a.clone();
            for y in c.g.permanents_of(A) {
                if y != id {
                    c.dev(DevOp::Tap {
                        card: y,
                        tapped: true,
                    })
                }
            }
            let plain = c.add(db, "Eldrazi Mimic", Hand);
            assert!(c.legal(plain).is_empty());
            c.perm("Mind Stone");
            assert_eq!(c.g.player(A).pool.total(), 1);
            let mut m = old.clone();
            m.modes = vec![1];
            m.aim = O(foe);
            m.perm(n);
            moved(&m.g, foe, Graveyard);
            assert_eq!(m.deck(A), deck)
        }
        11 => {
            assert!(t.kw(id, Reach) && t.g.can_block(id, t.foe(DRAKE)));
            a.dev(DevOp::Remove {
                card: a.find(A, F, Graveyard),
            });
            a.next();
            assert_eq!(a.own(n), id);
            assert!(!a.g.shows_back(id))
        }
        12 => {
            let j = a.tapped();
            a.perm("Mind Stone");
            assert_eq!(a.tapped(), j + 1);
            a.cast("Divination", d());
            assert_eq!(a.tapped(), j + 3);
            a.phase(A, Step::BeginCombat);
            assert!(a.legal(id).is_empty())
        }
        13 => {
            assert_eq!(t.deck(A), deck - 3);
            assert_eq!(t.hand(A), hand + 1);
            t.card(BEAR);
            assert_eq!(t.life().0, 39);
            a.yes = false;
            a.next();
            assert_eq!(a.own(n), id)
        }
        _ => unreachable!(),
    }
    t.aim = P(B);
    t.fallback = Some(O(t.foe(ROCK)));
    t.prefer = "";
    match i {
        0 | 11 | 2 | 13 => t.next(),
        1 | 3 => t.phase(A, Step::End),
        4 | 7 => t.phase(A, Step::BeginCombat),
        5 | 6 => t.auto(p, 1),
        10 | 12 => t.auto(p, 0),
        8 | 9 => {
            t.next();
            t.attack(&[p, s])
        }
        _ => unreachable!(),
    }
    let x = t.own(main);
    assert_eq!(t.g.card_view(x).name, row["back"].as_str().unwrap());
    assert!(t.g.shows_back(x));
    assert_eq!(t.g.merged_cards(x).len(), 2);
    assert_eq!(
        t.g.mana_value_of(x),
        t.g.mana_value_of(p) + t.g.mana_value_of(s)
    );
    assert!(t.board(A, mate).is_empty());
    assert!(t.g.player(A).exile.is_empty());
    split(&t, x, p, s, db);
    if matches!(i, 4 | 7 | 2 | 13) {
        menace(t.clone(), x)
    }
    if i == 5 {
        let mut second = t.clone();
        second.next();
        second.add(db, mate, Battlefield);
        second.add(db, main, Battlefield);
        let land = second
            .board(A, main)
            .into_iter()
            .find(|&id| id != x)
            .unwrap();
        second.auto(land, 1);
        assert_eq!(second.board(A, main).len(), 1);
        assert_eq!(second.grave(A), 2);
        second.find(A, main, Graveyard);
        second.find(A, mate, Graveyard);
    }
    match i {
        0 | 11 => {
            assert!(t.kw(x, Trample) && t.kw(x, Vigilance) && t.kw(x, Reach) && t.kw(x, Haste));
            let count = if i == 0 { 6 } else { 4 };
            assert_eq!(t.stats(x), (15 + count, 15 + count));
            assert_eq!(
                t.board(A, F).iter().filter(|&&y| t.g.obj(y).tapped).count(),
                count as usize
            );
            let y = t.own("Island");
            t.activate(x, one(O(y)));
            assert_eq!(t.plus(y), 4);
            assert_eq!(t.stats(y), (4, 4));
            assert!(t.kw(y, Haste) && t.g.characteristics(y).types.has_subtype("Elemental"))
        }
        1 | 3 => {
            assert_eq!(t.stats(x), (9, 10));
            for k in [Flying, FirstStrike, Vigilance, Lifelink] {
                assert!(t.kw(x, k))
            }
            t.phase(B, Step::Main1);
            let sj = t.find(B, SHOCK, Hand);
            assert!(t.g.legal_actions_of_card(B, sj).is_empty());
            let bj = t.find(B, BALOTH, Hand);
            assert!(!t.g.legal_actions_of_card(B, bj).is_empty());
            t.phase(A, Step::Main1);
            t.attack(&[x]);
            t.post();
            assert_eq!(t.life(), (49, 31));
            assert!(!t.g.obj(x).tapped)
        }
        4 | 7 => {
            assert_eq!(t.stats(x), (5, 6));
            assert!(t.kw(x, Haste) && t.kw(x, Menace));
            assert_eq!(t.stats(b), (3, 2));
            assert!(t.kw(b, Menace));
            t.attack(&[x, b]);
            t.post();
            assert_eq!(t.life().1, 32);
            t.next();
            assert!(!t.kw(b, Menace));
            assert_eq!(t.stats(b), (2, 2))
        }
        5 | 6 => {
            assert_eq!(t.stats(x), (7, 4));
            assert!(t.kw(x, Trample) && t.kw(x, Haste));
            t.attack(&[x]);
            let y = t.tok("Horror", 2);
            assert_eq!(t.stats(y), (3, 2));
            assert!(t.g.obj(y).tapped);
            t.post();
            assert_eq!(t.life().1, 27)
        }
        8 | 9 => {
            assert_eq!(t.stats(x), (9, 9));
            assert!(t.g.obj(x).tapped);
            assert_eq!(t.life(), (42, 35));
            assert_eq!(t.hand(B), 2);
            assert!(t.board(B, ROCK).is_empty());
            t.post();
            assert_eq!(t.life().1, 26);
            t.next();
            t.modes = vec![3, 4, 5];
            t.attack(&[x]);
            assert!(t.kw(x, Menace) && t.kw(x, Trample));
            assert_eq!(t.stats(foe), (3, 3));
            assert!(t.g.obj(t.tok("Powerstone", 2)).tapped)
        }
        10 | 12 => {
            assert_eq!(t.count(x), 7);
            let mut a = t.clone();
            a.auto(x, 0);
            assert_eq!(a.life().0, 42);
            assert_eq!(a.count(x), 9);
            let j = a.tapped();
            a.perm("Mind Stone");
            assert_eq!(a.tapped(), j);
            let h = a.hand(A);
            a.auto(x, 1);
            assert_eq!(a.hand(A), h + 1);
            assert!(a.legal(x).is_empty());
            a.next();
            a.auto(x, 4);
            assert_eq!(a.own(ROCK), t.own(ROCK));
            assert!(a.board(B, BALOTH).is_empty());
            let mut a = t.clone();
            a.auto(x, 2);
            a.auto(x, 2);
            a.tok("Soldier", 4);
            assert!(a.legal(x).is_empty());
            t.act(x, 3, one(O(foe)));
            moved(&t.g, foe, Exile);
        }
        2 | 13 => {
            assert_eq!(t.stats(x), (7, 6));
            for k in [Vigilance, Menace, Trample, Reach, Haste] {
                assert!(t.kw(x, k))
            }
            assert_eq!(t.tapped(), 5);
            t.attack(&[x]);
            t.post();
            assert_eq!(t.life().1, 33);
            assert!(!t.g.obj(x).tapped)
        }
        _ => unreachable!(),
    }
}
