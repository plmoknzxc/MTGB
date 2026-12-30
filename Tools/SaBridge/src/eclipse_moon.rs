//! Cast the front and drive the printed transition through legal stack and turn actions.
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
                Decision::PickOptions {
                    purpose: Purpose::ChoosePlayer,
                    ..
                }
                | Decision::PickCards {
                    purpose: Purpose::AuraHost,
                    ..
                } => panic!("Unexpected second choice for Aura host"),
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
        let selected = c.sacrifice.clone();
        if !selected.is_empty() {
            let mut invalid = c.clone();
            invalid.sacrifice[0] = self.foe(BALOTH);
            let mut reject = self.g.clone();
            assert!(reject
                .submit(
                    A,
                    Action::Activate {
                        source: src,
                        index: 0,
                        choices: invalid
                    }
                )
                .is_err());
        }
        self.play(Action::Activate {
            source: src,
            index: 0,
            choices: c,
        });
        for object in selected {
            assert!(!self.g.battlefield.contains(&object));
            assert!(self.g.stack.iter().any(|item| item.source == src));
        }
        self.settle()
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

impl Table {
    fn face(&self, id: ObjectId, row: &Value, back: bool) {
        let v = self.g.card_view(id);
        assert_eq!(self.g.obj(id).zone, Battlefield);
        assert_eq!(
            v.name,
            row[if back { "back" } else { "name" }].as_str().unwrap()
        );
        assert_eq!(v.back_face, back);
        if let Some(x) = row[if back { "back_stats" } else { "front_stats" }].as_array() {
            let pt = (x[0].as_i64().unwrap() as i32, x[1].as_i64().unwrap() as i32);
            assert_eq!(
                self.stats(id),
                (
                    pt.0 + self.plus(id)
                        + if back && (row["moon"] == 7 || row["moon"] == 82) {
                            2
                        } else {
                            0
                        },
                    pt.1 + self.plus(id)
                ),
                "unexpected creature size for {}",
                v.name
            );
        }
    }
    fn kill(&mut self, id: ObjectId) -> ObjectId {
        self.cast("Murder", one(O(id)));
        moved(&self.g, id, Graveyard)
    }
    fn zap(&mut self, target: Target) {
        self.cast(SHOCK, one(target))
    }
    fn count(&self, id: ObjectId) -> i32 {
        self.g.obj(id).counters.values().sum()
    }
    fn ab(&mut self, source: ObjectId, index: usize, choices: Choices) {
        self.run(Action::Activate {
            source,
            index,
            choices,
        })
    }
    fn mana(&mut self, id: ObjectId) {
        self.run(Action::ActivateMana {
            source: id,
            index: 0,
            color: Some(mtg_engine::mana::Color::G),
        })
    }
}
fn sac(ids: &[ObjectId]) -> Choices {
    Choices {
        sacrifice: ids.to_vec(),
        ..Default::default()
    }
}
fn discard(id: ObjectId) -> Choices {
    Choices {
        discard: vec![id],
        ..Default::default()
    }
}
fn wolf(t: &mut Table, id: ObjectId, row: &Value, i: u64) {
    let old = row["route"] == "old";
    let rock = if i == 22 { t.foe(DRAKE) } else { t.foe(ROCK) };
    t.aim = if i == 3 { O(rock) } else { P(B) };
    match i {
        6 => assert!(t.kw(id, Keyword::Hexproof)),
        22 => assert!(t.board(B, ROCK).is_empty()),
        27 => {
            t.activate(id, Choices::default());
            assert_eq!(t.token(A, "Wolf").len(), 1)
        }
        52 => {
            let p = t.stats(id).0;
            t.activate(id, Choices::default());
            assert!(t.kw(id, Keyword::FirstStrike));
            assert_eq!(t.stats(id).0, p + 1)
        }
        77 => {
            let x = t.own(BEAR);
            t.activate(id, one(O(x)));
            assert_eq!(t.plus(x), 1)
        }
        79 => {
            assert_eq!(t.life(), (42, 40));
            assert_eq!(t.token(A, "Wolf").len(), 1)
        }
        80 => {
            let p = t.stats(id).0;
            t.activate(id, Choices::default());
            assert_eq!(t.stats(id).0, p + 2)
        }
        81 => assert_eq!(t.token(A, "Insect").len(), 1),
        119 => {
            assert_eq!(t.hand(A), 4);
            assert_eq!(t.stats(id), (4, 4))
        }
        141 => assert_eq!(t.token(A, "Wolf").len(), 2),
        160 => {
            let p = t.stats(id).0;
            t.activate(id, Choices::default());
            assert_eq!(t.stats(id).0, p + 2)
        }
        _ => (),
    }
    if i == 6 || i == 116 {
        t.aim = O(t.own(BEAR))
    }
    t.phase(B, Step::Main1); // one spell leaves face unchanged
    t.face(id, row, false);
    if i == 6 {
        assert_eq!(t.plus(t.own(BEAR)), 2)
    }
    t.phase(A, Step::Main1); // opponent cast no spells
    t.face(id, row, true);
    back_checks(t, id, i);
    match i {
        3 => {
            moved(&t.g, rock, Graveyard);
            assert_eq!(t.life().1, 37)
        }
        6 => assert!(t.kw(t.own(BEAR), Keyword::Hexproof)),
        9 => {
            t.activate(id, one(P(B)));
            assert_eq!(t.life().1, 39)
        }
        15 => assert!(t.kw(id, Keyword::Reach)),
        22 | 150 => assert!(t.kw(id, Keyword::FirstStrike)),
        27 | 70 | 75 | 77 | 83 => assert!(t.kw(id, Keyword::Trample)),
        38 => {
            let x = t.foe(DRAKE);
            t.activate(id, one(O(x)));
            moved(&t.g, x, Graveyard);
            assert_eq!(t.g.obj(id).damage, 2)
        }
        53 | 57 | 123 | 151 | 154 => assert!(t.kw(id, Keyword::Menace)),
        79 => assert_eq!(t.life().1, 38),
        90 => assert!(t.kw(id, Keyword::DoubleStrike) && t.kw(id, Keyword::Menace)),
        119 => {
            let n = (t.hand(A) + t.hand(B)) as i32;
            assert_eq!(t.stats(id), (n, n))
        }
        120 | 139 => assert!(t.kw(id, Keyword::Vigilance)),
        145 => {
            t.activate(id, Choices::default());
            assert_eq!(t.g.obj(id).regen_shields, 1)
        }
        160 => {
            let p = t.stats(id).0;
            t.activate(id, Choices::default());
            assert_eq!(t.stats(id).0, p + 4)
        }
        _ => (),
    }
    if i == 67 {
        t.attack(&[id]);
        t.post()
    }
    t.cast(ROCK, Choices::default());
    t.cast(ROCK, Choices::default());
    assert!(t.g.card_view(id).back_face);
    t.phase(B, Step::Main1);
    t.face(id, row, false);
    if i == 79 {
        assert_eq!(t.life().0, 44);
        assert_eq!(t.token(A, "Wolf").len(), 2)
    }
    if i == 100 {
        assert_eq!(t.token(A, "Wolf").len(), 1)
    }
    if !old {
        assert!(t.g.obj(id).def.extra.daybound)
    }
}
fn disturb(t: &mut Table, id: ObjectId, row: &Value, i: u64) {
    let bear = t.own(BEAR);
    if i == 21 {
        assert_eq!(t.token(A, "Spirit").len(), 1)
    }
    if i == 42 {
        assert_eq!(t.deck(A), 23)
    }
    if i == 98 {
        t.cast(ROCK, Choices::default());
        assert_eq!(t.life().0, 41)
    }
    let grave = t.kill(id);
    if i == 35 {
        assert_eq!(t.deck(A), 22)
    }
    t.next();
    let aura = row["back_stats"].is_null();
    let mut c = if !aura {
        Choices::default()
    } else if i == 51 {
        one(P(B))
    } else {
        one(O(bear))
    };
    c.face = Some(0);
    let paid = t.tapped();
    let spell = t.put_on_stack(grave, c);
    assert!(t.tapped() > paid);
    assert_eq!(t.g.card_view(spell).name, row["back"].as_str().unwrap());
    t.settle();
    let back = moved(&t.g, spell, Battlefield);
    t.face(back, row, true);
    back_checks(t, back, i);
    if !aura {
        assert!(t.kw(back, Keyword::Flying))
    } else if i != 51 {
        assert_eq!(t.g.obj(back).attached_to, Some(bear))
    }
    match i {
        11 | 104 => assert!(t.kw(back, Keyword::Vigilance)),
        13 => assert_eq!(t.stats(bear), (0, 2)),
        21 => assert_eq!(t.token(A, "Spirit").len(), 2),
        26 => assert!(t.kw(back, Keyword::FirstStrike)),
        34 => assert!(t.kw(back, Keyword::Deathtouch)),
        43 => {
            let x = t.foe(BALOTH);
            t.aim = O(x);
            t.attack(&[bear]);
            assert!(t.g.obj(x).tapped);
            t.post()
        }
        45 => assert_eq!(t.stats(bear), (4, 4)),
        51 => {
            t.next();
            assert_eq!(t.count(back), 1)
        }
        88 => assert!(t.kw(bear, Keyword::Lifelink)),
        94 => {
            assert!(t.kw(bear, Keyword::Flying));
            assert_eq!(t.stats(bear), (3, 3))
        }
        101 => {
            t.next();
            assert!(t.token(A, "Spirit").iter().any(|&x| t.stats(x) == (2, 2)))
        }
        102 => {
            let n = t.hand(A);
            t.attack(&[bear]);
            t.post();
            assert_eq!(t.hand(A), n + 1)
        }
        143 => assert!(t.kw(bear, Keyword::DoubleStrike)),
        _ => (),
    }
    t.cast(if aura { "Disenchant" } else { "Murder" }, one(O(back)));
    let out = moved(&t.g, back, Exile);
    assert_eq!(t.g.card_view(out).name, row["name"].as_str().unwrap());
}
pub(super) fn check(g: Game, row: &Value, _db: &mut CardDb) {
    let mut t = Table::new(g);
    let i = row["moon"].as_u64().unwrap();
    let name = row["name"].as_str().unwrap();
    if matches!(i, 33 | 135 | 148 | 157) {
        boundary(row, _db);
    }
    front_checks(row, _db, i);
    if i == 157 {
        let mut spec = row["fixture"].clone();
        let p = &mut spec["players"][0];
        p["library"] = serde_json::json!(vec!["Forest"; 10]);
        p["hand"] = serde_json::json!([name, ROCK]);
        let mut alt = Table::new(
            mtg_engine::scenario::build(_db, &serde_json::from_value(spec).unwrap()).unwrap(),
        );
        alt.cast(name, Choices::default());
        let source = alt.own(name);
        alt.next();
        alt.activate(source, Choices::default());
        alt.cast(ROCK, Choices::default());
        alt.face(source, row, false);
        let x = alt.find(A, "Forest", Exile);
        alt.run(Action::PlayLand {
            card: x,
            back: false,
        });
        moved(&alt.g, x, Battlefield);
        alt.face(source, row, true)
    }
    let bear = t.own(BEAR);
    let rock = t.own(ROCK);
    let foe = t.foe(BALOTH);
    let target = t.foe(ROCK);
    t.aim = match i {
        22 => O(target),
        62 => O(t.find(A, BEAR, Graveyard)),
        _ => P(B),
    };
    t.prefer = match i {
        5 => "Plains",
        50 => ROCK,
        101 => BEAR,
        109 => SHOCK,
        _ => "",
    };
    let spell = t.put_on_stack(t.card(name), Choices::default());
    t.settle();
    let id = moved(&t.g, spell, Battlefield);
    if i != 101 {
        t.face(id, row, false)
    }
    let mut back = id;
    let no = Choices::default;
    match row["route"].as_str().unwrap() {
        "day" | "old" => return wolf(&mut t, id, row, i),
        "disturb" => return disturb(&mut t, id, row, i),
        "other" => (),
        _ => panic!("unknown transform route"),
    }

    match i {
        0 | 30 | 36 | 39 | 40 | 50 | 66 | 82 | 121 => {
            if i == 82 {
                t.yes = false;
            }
            let gy = t.grave(A);
            t.next();
            if i == 0 || i == 39 {
                assert_eq!(t.grave(A), gy + 1)
            }
        }
        1 | 69 | 96 | 148 => {
            t.cast("Murder", one(O(id)));
            let dead = t.g.obj(id).moved_to.unwrap();
            if i == 96 {
                t.phase(A, Step::End)
            }
            back = moved(&t.g, dead, Battlefield);
        }
        2 | 5 | 16 | 19 | 24 | 31 | 32 | 60 | 68 | 72 | 86 | 87 | 89 | 105 | 107 | 113 | 122
        | 124 | 125 | 127 | 131 | 133 | 134 | 137 | 144 | 146 => {
            if i == 5 {
                assert_eq!(t.hand(A), 1);
                t.card("Plains");
            }
            if i == 72 {
                assert_eq!(t.life().0, 43)
            }
            if i == 105 {
                assert_eq!((t.deck(A), t.deck(B)), (22, 22));
                t.aim = O(t.find(A, BEAR, Graveyard))
            }
            if i == 89 || i == 72 {
                t.aim = O(target)
            }
            if i == 31 {
                t.prefer = ROCK
            }
            t.activate(id, no());
        }
        4 => {
            t.attack(&[bear, rock]);
            assert_eq!(t.g.player(A).pool.total(), 2)
        }
        7 => {
            t.activate(t.own("Bonesplitter"), one(O(id)));
            t.aim = O(foe);
            t.phase(A, Step::End);
            moved(&t.g, foe, Exile);
        }
        12 | 41 | 138 => {
            t.zap(O(rock));
            moved(&t.g, rock, Graveyard);
        }
        14 => {
            t.cast("Village Rites", sac(&[id]));
            let dead = moved(&t.g, id, Graveyard);
            assert_eq!(t.hand(A), 2);
            t.phase(A, Step::End);
            back = moved(&t.g, dead, Battlefield);
        }
        17 => {
            t.next();
            t.activate(id, no());
            assert_eq!(t.token(A, "Vampire").len(), 1);
            t.ab(id, 1, no())
        }
        18 | 48 | 71 => {
            let card = t.card(BEAR);
            t.activate(id, discard(card));
            moved(&t.g, card, Graveyard);
        }
        25 => t.phase(A, Step::BeginCombat),
        28 | 142 => {
            t.next();
            let x = if i == 28 {
                t.own("Vampire Lacerator")
            } else {
                bear
            };
            t.activate(
                id,
                Choices {
                    cost_picks: vec![vec![x]],
                    ..no()
                },
            );
            assert!(t.g.obj(x).tapped && t.g.obj(id).tapped)
        }
        29 => {
            t.next();
            t.prefer = BEAR;
            t.activate(id, no());
            assert!(!t.g.obj(id).tapped)
        }
        37 => {
            t.cast("Thraben Inspector", no());
            let clue = t.token(A, "Clue")[0];
            t.activate(clue, no());
            assert_eq!(t.hand(A), 1)
        }
        44 | 112 | 136 => {
            let total = if i == 136 { 4 } else { 3 };
            for k in 1..=total {
                t.zap(P(B));
                if i == 136 {
                    assert_eq!(t.count(id), 4 - k)
                } else {
                    assert_eq!(
                        t.token(A, if i == 44 { "Wizard" } else { "Zombie" }).len(),
                        k as usize
                    )
                }
                if k < total {
                    assert!(!t.g.card_view(id).back_face)
                }
            }
            if i == 112 {
                assert!(!t.g.card_view(id).back_face);
                t.next()
            }
        }
        47 | 111 => {
            if i == 111 {
                assert_eq!(t.life().0, 41);
                t.next()
            }
            let h = t.hand(A);
            t.activate(id, sac(&[rock]));
            moved(&t.g, rock, Graveyard);
            if i == 47 {
                assert_eq!(t.hand(A), h + 1)
            }
        }
        49 => {
            t.zap(P(A));
            assert_eq!(t.life().0, 3)
        }
        54 => t.zap(P(B)),
        55 => {
            for k in 1..=3 {
                t.next();
                t.mana(id);
                assert_eq!(t.count(id), k);
                assert!(!t.g.card_view(id).back_face)
            }
            t.phase(A, Step::End);
            assert!(!t.g.obj(id).tapped)
        }
        61 => {
            t.activate(id, one(O(t.own(BALOTH))));
            back = moved(&t.g, t.g.obj(id).moved_to.unwrap(), Battlefield)
        }
        63 => {
            t.next();
            let gy = t.grave(A);
            t.activate(id, no());
            assert_eq!(t.grave(A), gy + 2)
        }
        95 | 110 | 118 => {
            t.cast(
                "Healing Salve",
                Choices {
                    modes: vec![0],
                    ..one(P(A))
                },
            );
            assert_eq!(t.life().0, 43);
            t.phase(A, Step::End);
            if i == 118 {
                assert_eq!(t.token(A, "Blood").len(), 1);
                t.next();
                t.cast(
                    "Healing Salve",
                    Choices {
                        modes: vec![0],
                        ..one(P(A))
                    },
                );
                t.next();
                let blood = t.token(A, "Blood");
                assert_eq!(blood.len(), 2);
                t.activate(id, sac(&blood));
                assert!(t.token(A, "Blood").is_empty())
            }
        }
        97 => {
            for k in 1..=5 {
                t.activate(id, no());
                assert_eq!(t.count(id), k % 5);
                assert_eq!(t.g.card_view(id).back_face, k == 5)
            }
        }
        114 => {
            t.cast("Tormenting Voice", discard(t.card(BEAR)));
            assert_eq!(t.hand(A), 2);
            t.phase(A, Step::End)
        }
        115 => t.activate(id, sac(&[t.own("Elite Vanguard")])),
        126 => {
            t.cast("Lava Axe", one(P(B)));
            assert_eq!(t.count(id), 5);
            t.zap(P(B));
            assert_eq!(t.count(id), 6);
            t.zap(P(B));
            assert_eq!(t.count(id), 0)
        }
        129 | 147 => {
            t.next();
            t.aim = O(foe);
            t.attack(&[id]);
            t.post();
            assert!(t.life().1 < 40)
        }
        149 => {
            t.activate(id, no());
            t.next();
            t.ab(id, 1, no())
        }
        155 => {
            for (k, x) in t.board(A, ROCK).into_iter().enumerate() {
                t.zap(O(x));
                assert_eq!(t.token(A, "Blood").len(), k + 1);
                assert_eq!(t.g.card_view(id).back_face, k == 4)
            }
        }
        156 => {
            t.activate(id, sac(&[rock, bear, t.own(BALOTH)]));
            assert_eq!(t.g.permanents_of(B).len(), 1)
        }
        157 => {
            t.next();
            t.activate(id, no());
            assert_eq!(t.life().0, 38);
            let x = t.find(A, ROCK, Exile);
            let a = t
                .legal(x)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            t.run(a);
            moved(&t.g, t.g.obj(x).moved_to.unwrap(), Battlefield);
        }
        _ => panic!("missing transition {name}"),
    }
    t.face(back, row, true);
    back_checks(&t, back, i);
    match i {
        0 | 40 | 68 | 71 | 137 => assert!(t.kw(back, Keyword::Flying)),
        1 => {
            t.phase(B, Step::Main1);
            assert_eq!(t.life(), (41, 39))
        }
        2 => {
            assert!(t.kw(id, Keyword::Deathtouch));
            t.next();
            let n = t.hand(A);
            t.attack(&[id]);
            t.post();
            assert_eq!(t.hand(A), n + 1)
        }
        4 => {
            let p = t.stats(id).0;
            t.activate(id, one(O(bear)));
            assert_eq!(t.stats(id).0, p + 1);
            assert_eq!(t.stats(bear).0, 3)
        }
        5 | 41 => assert!(t.kw(back, Keyword::Lifelink)),
        12 => {
            t.next();
            t.aim = O(t.find(A, ROCK, Graveyard));
            t.attack(&[id]);
            assert!(t.g.obj(t.own(ROCK)).tapped)
        }
        16 => {
            let x = t.token(A, "Saproling")[0];
            assert_eq!(t.stats(x), (1, 1))
        }
        17 => {
            let x = t.token(A, "Vampire")[0];
            assert_eq!(t.stats(x), (4, 4));
            t.next();
            t.activate(id, no());
            assert_eq!(t.token(A, "Vampire").len(), 2)
        }
        18 => {
            assert!(t.g.obj(id).tapped && t.kw(id, Keyword::Indestructible));
            assert_eq!(t.stats(id), (4, 4))
        }
        19 => assert!(t.kw(back, Keyword::Menace)),
        24 => assert_eq!(t.g.player(A).exile.len(), 1),
        25 => {
            t.next();
            t.activate(
                id,
                Choices {
                    targets: vec![vec![P(B)]],
                    ..sac(&[bear])
                },
            );
            assert_eq!(t.life().1, 38)
        }
        29 => {
            t.phase(A, Step::End);
            t.face(id, row, false);
            assert!(t.g.obj(id).tapped)
        }
        30 => {
            t.phase(A, Step::End);
            assert_eq!(t.life().0, 39)
        }
        31 => {
            assert!(t.kw(id, Keyword::Menace));
            t.find(B, ROCK, Graveyard);
            assert_eq!(t.hand(B), 2)
        }
        32 => {
            t.next();
            t.attack(&[id]);
            t.post();
            assert_eq!(t.g.player(A).pool.total(), 2)
        }
        39 => {
            t.aim = O(t.find(A, BEAR, Graveyard));
            t.next();
            assert_eq!(t.plus(id), 1)
        }
        44 => {
            for x in t.token(A, "Wizard") {
                assert_eq!(t.stats(x), (3, 2));
                assert!(t.kw(x, Keyword::Flying))
            }
            t.zap(P(B));
            assert_eq!(t.token(A, "Wizard").len(), 4)
        }
        48 => assert!(t.kw(id, Keyword::Hexproof) && t.kw(id, Keyword::Indestructible)),
        49 => {
            assert_eq!(t.stats(id), (3, 3));
            t.next();
            t.attack(&[id]);
            assert_eq!(t.stats(id), (6, 6))
        }
        50 => {
            let x = t.token(A, "Eldrazi")[0];
            assert!(t.kw(x, Keyword::Vigilance));
            t.activate(id, sac(&[bear]));
            assert_eq!(t.token(A, "Eldrazi").len(), 2)
        }
        54 => {
            t.zap(P(B));
            assert_eq!(t.count(id), 1);
            t.activate(id, no());
            assert_eq!(t.count(id), 0);
            assert_eq!(t.g.player(A).exile.len(), 1)
        }
        55 => {
            t.next();
            assert_eq!(t.g.player(A).pool.total(), 1)
        }
        60 => {
            t.next();
            t.aim = O(bear);
            t.attack(&[id]);
            assert_eq!(t.stats(bear), (5, 5))
        }
        61 => {
            t.activate(back, no());
            assert_eq!(t.stats(t.token(A, "Golem")[0]), (4, 4))
        }
        66 => {
            assert_eq!(t.stats(id), (4, 4));
            t.phase(A, Step::End);
            assert_eq!(t.stats(id), (5, 5))
        }
        69 => {
            t.activate(back, one(O(bear)));
            assert_eq!(t.stats(bear), (3, 3))
        }
        72 | 89 => {
            moved(&t.g, target, Graveyard);
        }
        87 => {
            let p = t.stats(id).0;
            t.zap(P(B));
            assert_eq!(t.stats(id).0, p + 2)
        }
        95 | 97 | 134 | 138 => assert!(t.kw(id, Keyword::Trample)),
        105 => assert_eq!(t.board(A, BEAR).len(), 2),
        110 => {
            t.activate(id, no());
            assert!(t.kw(id, Keyword::Deathtouch))
        }
        112 => {
            for x in t.token(A, "Zombie") {
                assert_eq!(t.stats(x), (3, 3));
                assert!(t.g.card_view(x).keywords.is_empty())
            }
            t.next();
            t.face(id, row, false)
        }
        113 => {
            t.next();
            t.kill(id);
            assert_eq!(t.g.permanents_of(B).len(), 3)
        }
        114 => {
            t.next();
            t.attack(&[id]);
            assert_eq!(t.life(), (41, 39))
        }
        115 => {
            t.next();
            assert!(t.g.obj(id).tapped);
            assert_eq!(t.life().0, 31)
        }
        118 => {
            t.activate(id, no());
            assert_eq!(t.life(), (48, 38))
        }
        121 => {
            t.next();
            t.face(id, row, false)
        }
        122 => {
            t.next();
            t.prefer = ROCK;
            let p = t.stats(id);
            t.attack(&[id]);
            assert_eq!(t.stats(id), (p.0 + 2, p.1 + 1))
        }
        124 => {
            t.next();
            t.attack(&[id]);
            t.post();
            assert_eq!(t.token(A, "Eldrazi").len(), 1)
        }
        125 => assert_eq!(t.board(A, "Forest").len(), 3),
        126 => {
            let hp = t.life().1;
            t.zap(P(B));
            assert_eq!(t.life().1, hp - 4)
        }
        127 => {
            t.next();
            t.aim = P(B);
            t.attack(&[id]);
            assert_eq!(t.life().1, 38)
        }
        129 => {
            assert_eq!(t.g.obj(id).attached_to, Some(foe));
            assert_eq!(t.g.obj(foe).controller, A)
        }
        131 => {
            t.next();
            t.attack(&[id]);
            assert_eq!(
                t.g.permanents_of(A)
                    .iter()
                    .filter(|&&x| t.g.obj(x).token)
                    .count(),
                1
            );
            t.phase(A, Step::End);
            assert!(t.g.permanents_of(A).iter().all(|&x| !t.g.obj(x).token))
        }
        133 => assert!(t.kw(id, Keyword::Vigilance)),
        136 => {
            moved(&t.g, bear, Hand);
            moved(&t.g, foe, Hand);
            assert!(t.board(A, ROCK).is_empty())
        }
        142 | 149 => {
            let p = t.stats(id).0;
            t.activate(id, no());
            assert_eq!(t.stats(id).0, p + 1)
        }
        144 => {
            t.next();
            t.run(Action::ActivateMana {
                source: id,
                index: 0,
                color: None,
            });
            assert_eq!(t.g.player(A).pool.total(), 2)
        }
        146 => {
            assert_eq!(t.stats(bear), (3, 3));
            assert!(t.kw(bear, Keyword::Trample) && t.kw(bear, Keyword::Haste))
        }
        148 => {
            assert_eq!(t.g.obj(back).attached_to, Some(foe));
            let mut lose_host = t.clone();
            lose_host.prefer = BALOTH;
            lose_host.next();
            moved(&lose_host.g, foe, Graveyard);
            moved(&lose_host.g, back, Graveyard);
            assert_eq!(lose_host.life().1, 39);
            t.prefer = ROCK;
            t.next();
            assert_eq!(t.g.permanents_of(B).len(), 3);
            assert_eq!(t.life().1, 39);
            assert_eq!(t.g.obj(back).attached_to, Some(foe));
        }
        155 => {
            let x = t.token(A, "Blood")[0];
            t.aim = O(x);
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.stats(x), (2, 2));
            assert!(t.kw(x, Keyword::Flying) && t.kw(x, Keyword::Haste))
        }
        _ => (),
    }
}

// Additional branches use independent legal casts so the baseline day-night
// schedule, attack counts and sacrificed objects remain unchanged.
fn mana_output(t: &mut Table, id: ObjectId, any: bool, n: u32) {
    let color = any.then_some(mtg_engine::mana::Color::G);
    t.run(Action::ActivateMana {
        source: id,
        index: 0,
        color,
    });
    assert!(t.g.obj(id).tapped);
    assert_eq!(t.g.player(A).pool.counts(), [0, 0, 0, 0, n, 0]);
}
fn front_checks(row: &Value, db: &mut CardDb, i: u64) {
    if !matches!(
        i,
        5 | 69
            | 1
            | 21
            | 45
            | 51
            | 88
            | 94
            | 101
            | 102
            | 129
            | 143
            | 39
            | 82
            | 6
            | 9
            | 13
            | 20
            | 26
            | 27
            | 36
            | 37
            | 38
            | 43
            | 46
            | 48
            | 62
            | 65
            | 77
            | 78
            | 81
            | 83
            | 85
            | 87
            | 93
            | 99
            | 100
            | 106
            | 108
            | 109
            | 120
            | 130
            | 133
            | 144
            | 145
            | 146
            | 152
            | 154
            | 159
    ) {
        return;
    }
    let name = row["name"].as_str().unwrap();
    let mut spec = row["fixture"].clone();
    let p = &mut spec["players"][0];
    p["hand"] = serde_json::json!([
        name,
        SHOCK,
        "Murder",
        "Watchwolf",
        "Thraben Inspector",
        BEAR
    ]);
    if matches!(i, 13 | 21 | 43 | 45 | 65 | 88 | 94 | 101 | 102 | 143) {
        p["hand"] = serde_json::json!([name, "Murder", "Murder", "Disenchant"])
    }
    if i == 36 {
        p["graveyard"] = serde_json::json!([SHOCK, SHOCK]);
    }
    p["battlefield"].as_array_mut().unwrap().extend(
        serde_json::json!([
            "Watchwolf",
            "Elite Vanguard",
            "Mountain",
            "Mountain",
            "Swamp",
            "Swamp",
            "Island"
        ])
        .as_array()
        .unwrap()
        .iter()
        .cloned(),
    );
    let b = &mut spec["players"][1];
    b["hand"] = serde_json::json!([ROCK, SHOCK]);
    b["battlefield"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!("Mountain"));
    let mut t = Table::new(
        mtg_engine::scenario::build(db, &serde_json::from_value(spec).unwrap()).unwrap(),
    );
    let no = Choices::default;
    let bear = t.own(BEAR);
    let wolf = t.own("Watchwolf");
    let foe = t.foe(BALOTH);
    let target = t.foe(ROCK);
    if i == 106 {
        t.phase(B, Step::Main1);
        t.me();
        let x = t.card(name);
        let a = t
            .legal(x)
            .into_iter()
            .find(|a| matches!(a, Action::Cast { .. }))
            .unwrap();
        t.run(a);
        assert_eq!(t.tapped(), 5);
        t.face(t.own(name), row, false);
        return;
    }
    t.aim = if i == 62 {
        O(t.find(A, BEAR, Graveyard))
    } else {
        P(B)
    };
    if i == 101 {
        t.prefer = BEAR
    }
    if i == 5 {
        t.yes = false
    }
    t.cast(name, no());
    let id = t.own(name);
    if i != 101 {
        t.face(id, row, false)
    }
    if matches!(i, 13 | 21 | 43 | 45 | 65 | 88 | 94 | 101 | 102 | 143) {
        let mut host = t.clone();
        let grave = host.kill(id);
        host.next();
        host.run(Action::Cast {
            card: grave,
            choices: Choices {
                face: Some(0),
                ..one(O(bear))
            },
        });
        let aura = host.own(name);
        assert_eq!(host.g.obj(aura).attached_to, Some(bear));
        host.next();
        host.kill(bear);
        moved(&host.g, aura, Exile);
        if !matches!(i, 13 | 43 | 65) {
            return;
        }
    }
    if i == 5 {
        assert_eq!(t.hand(A), 5);
        assert_eq!(t.deck(A), 25);
        return;
    }
    if i == 69 {
        t.cast("Murder", one(O(id)));
        let equipment = t.own(name);
        let human = t.own("Elite Vanguard");
        t.activate(equipment, one(O(human)));
        assert!(t.kw(human, Keyword::Menace));
        assert_eq!(t.stats(human), (3, 2));
        t.activate(equipment, one(O(bear)));
        assert!(!t.kw(human, Keyword::Menace) && !t.kw(bear, Keyword::Menace));
        return;
    }
    if i == 1 {
        t.cast("Murder", one(O(id)));
        let aura = t.own(name);
        t.face(aura, row, true);
        t.phase(B, Step::Main1);
        assert_eq!(t.life(), (41, 39));
        return;
    }
    if i == 51 {
        let mut front = t.clone();
        for n in 1..=3 {
            front.next();
            assert_eq!(front.count(id), n);
            assert_eq!(front.g.attack_candidates().contains(&id), n == 3);
        }
        front.attack(&[id]);
        assert!(!front.g.obj(id).tapped);
        let grave = t.kill(id);
        t.next();
        t.run(Action::Cast {
            card: grave,
            choices: Choices {
                face: Some(0),
                ..one(P(B))
            },
        });
        let aura = t.own(name);
        for n in 1..=2 {
            t.next();
            assert_eq!(t.count(aura), n)
        }
        t.until(|g| matches!(g.pending(), Decision::GameOver { .. }));
        assert!(t.g.player(B).lost && !t.g.player(A).lost);
        assert_eq!(t.count(aura), 3);
        return;
    }
    if i == 129 {
        t.next();
        t.aim = O(foe);
        t.attack(&[id]);
        t.post();
        assert_eq!(t.g.obj(id).attached_to, Some(foe));
        t.kill(foe);
        moved(&t.g, id, Graveyard);
        return;
    }
    if i == 39 {
        t.next();
        t.face(id, row, true);
        let card = t.find(A, "Forest", Graveyard);
        t.prefer = "Forest";
        t.aim = O(card);
        t.next();
        moved(&t.g, card, Exile);
        assert_eq!(t.plus(id), 0);
        return;
    }
    if i == 82 {
        t.yes = false;
        t.next();
        t.face(id, row, true);
        t.cast("Murder", one(O(t.foe("Elite Vanguard"))));
        assert_eq!(t.stats(id), (3, 3));
        return;
    }
    if i == 6 || i == 48 {
        if i == 48 {
            t.activate(id, discard(t.card(BEAR)));
            t.face(id, row, true)
        }
        t.phase(B, Step::Main1);
        let shock = t.find(B, SHOCK, Hand);
        assert!(t.g.submit(B, Action::cast(shock, vec![O(id)])).is_err());
        t.run(Action::cast(shock, vec![O(bear)]));
        if i == 6 {
            assert_eq!(t.g.obj(bear).damage, 2)
        } else {
            moved(&t.g, bear, Graveyard);
        }
        return;
    }
    if i == 108 {
        let mut front = t.clone();
        front.activate(id, one(O(target)));
        moved(&front.g, id, Graveyard);
        moved(&front.g, target, Graveyard);
    }
    if i == 26 {
        let grave = t.kill(id);
        t.next();
        t.run(Action::Cast {
            card: grave,
            choices: Choices {
                face: Some(0),
                ..no()
            },
        });
        let back = t.own(name);
        let ward = |t: &Table, x| {
            t.g.card_view(x)
                .keywords
                .iter()
                .any(|k| matches!(k, Keyword::Ward(_)))
        };
        assert!(ward(&t, bear) && !ward(&t, foe));
        t.phase(B, Step::Main1);
        let shock = t.find(B, SHOCK, Hand);
        t.yes = false;
        t.run(Action::cast(shock, vec![O(bear)]));
        assert_eq!(t.g.obj(bear).zone, Battlefield);
        t.phase(A, Step::Main1);
        assert!(t.g.card_view(back).back_face);
        return;
    }
    if i == 99 {
        t.phase(B, Step::Main1);
        let shock = t.find(B, SHOCK, Hand);
        t.play(Action::cast(shock, vec![P(A)]));
        let spell = moved(&t.g, shock, Stack);
        t.until(|g| matches!(g.pending(), Decision::Priority { player: A }));
        t.activate(id, one(O(spell)));
        moved(&t.g, id, Graveyard);
        moved(&t.g, spell, Graveyard);
        assert_eq!(t.life().0, 40);
        return;
    }
    if i == 83 {
        let mut transformed = t.clone();
        transformed.next();
        transformed.attack(&[bear]);
        assert_eq!(transformed.stats(bear), (5, 2));
        transformed.kill(id);
        assert_eq!(transformed.stats(bear), (2, 2));
    }
    if i == 37 {
        t.cast("Thraben Inspector", no());
        let clue = t.token(A, "Clue")[0];
        let n = t.tapped();
        t.activate(clue, no());
        assert_eq!(t.tapped(), n + 2);
        t.face(id, row, true);
        let mut attack = t.clone();
        attack.next();
        attack.attack(&[id]);
        attack.post();
        assert_eq!(attack.token(A, "Clue").len(), 1)
    }
    if matches!(
        i,
        9 | 13
            | 36
            | 38
            | 43
            | 62
            | 65
            | 78
            | 81
            | 83
            | 85
            | 93
            | 120
            | 130
            | 133
            | 144
            | 154
            | 159
    ) {
        t.phase(B, Step::Main1);
        let rock = t.find(B, ROCK, Hand);
        t.run(Action::cast(rock, vec![]));
        t.phase(A, Step::Main1);
        t.face(id, row, false);
    }
    match i {
        9 => {
            t.activate(id, one(P(B)));
            assert_eq!(t.life().1, 39);
            assert!(t.g.obj(id).tapped)
        }
        13 | 43 => {
            t.aim = O(foe);
            t.attack(&[id]);
            if i == 13 {
                assert_eq!(t.stats(foe), (2, 4))
            } else {
                assert!(t.g.obj(foe).tapped)
            }
        }
        36 => {
            t.run(Action::ActivateMana {
                source: id,
                index: 0,
                color: None,
            });
            assert_eq!(t.g.player(A).pool.total(), 1);
            assert_eq!(t.g.player(A).pool.free_counts(), [0; 6]);
            t.zap(P(B));
            t.next();
            t.face(id, row, true);
            let p = t.stats(id);
            let n = t.tapped();
            t.cast("Murder", one(O(foe)));
            assert_eq!(t.tapped() - n, 2);
            assert_eq!(t.stats(id), (p.0 + 1, p.1 + 1));
            t.phase(B, Step::Main1);
            assert_eq!(t.stats(id), p)
        }
        37 | 87 => {
            let p = t.stats(id);
            t.zap(P(B));
            assert_eq!(t.stats(id), (p.0 + 1, p.1 + 1));
            t.phase(B, Step::Main1);
            assert_eq!(t.stats(id), p)
        }
        38 => {
            let d = t.foe(DRAKE);
            t.activate(id, one(O(d)));
            moved(&t.g, d, Graveyard);
            assert!(t.g.obj(id).tapped)
        }
        46 => {
            let h = t.hand(A);
            let l = t.deck(A);
            t.prefer = BEAR;
            t.activate(id, no());
            assert_eq!(t.hand(A), h + 1);
            assert_eq!(t.deck(A), l - 1);
            t.next();
            let n = t.tapped();
            t.cast(BEAR, no());
            assert_eq!(t.tapped() - n, 1)
        }
        62 => {
            assert_eq!(t.life(), (41, 39));
            t.aim = O(t.find(A, ROCK, Graveyard));
            t.attack(&[id]);
            assert_eq!(t.life(), (42, 38))
        }
        65 => {
            let mut group = t.clone();
            group.attack(&[id, bear]);
            assert!(group.g.can_block(foe, id));
            t.attack(&[id]);
            assert!(!t.g.can_block(foe, id))
        }
        78 => {
            let card = t.card("Watchwolf");
            t.prefer = "Watchwolf";
            t.activate(id, no());
            moved(&t.g, card, Battlefield);
            assert!(!t.g.obj(id).tapped);
            let second = t.card(BEAR);
            t.prefer = BEAR;
            t.activate(id, no());
            moved(&t.g, second, Battlefield);
            assert!(t.g.obj(id).tapped)
        }
        81 => {
            t.attack(&[id]);
            assert_eq!(t.token(A, "Insect").len(), 2)
        }
        83 => {
            t.attack(&[bear]);
            assert_eq!(t.stats(bear), (3, 2));
            t.post();
            assert_eq!(t.stats(bear), (2, 2))
        }
        85 => {
            t.attack(&[id]);
            t.post();
            assert_eq!(t.g.player(A).pool.total(), 1)
        }
        93 | 130 => {
            let p = t.stats(id);
            t.zap(P(B));
            if i == 93 {
                assert_eq!(t.life().1, 37)
            } else {
                assert_eq!(t.stats(id), (p.0 + 1, p.1 + 1));
                t.phase(B, Step::Main1);
                assert_eq!(t.stats(id), p)
            }
        }
        100 => {
            let human = t.own("Elite Vanguard");
            assert_eq!(t.stats(human), (3, 2));
            assert_eq!(t.stats(wolf), (3, 3));
            t.next();
            t.face(id, row, true);
            assert_eq!(t.stats(human), (2, 1));
            assert_eq!(t.stats(wolf), (4, 4));
            t.kill(id);
            assert_eq!(t.stats(wolf), (3, 3));
        }
        109 => {
            assert_eq!(t.deck(A), 24);
            assert_eq!(t.grave(A), 6);
            assert_eq!(t.hand(A), 5)
        }
        120 | 144 | 159 => mana_output(&mut t, id, i == 159, 1),
        133 => extra_blocks(t, id),
        146 => {
            t.activate(id, no());
            assert_eq!(t.stats(bear), (3, 3));
            assert!(t.kw(bear, Keyword::Trample));
            assert_eq!(t.stats(foe), (4, 4));
            t.kill(id);
            assert_eq!(t.stats(bear), (2, 2));
            assert!(!t.kw(bear, Keyword::Trample) && !t.kw(bear, Keyword::Haste))
        }
        154 => {
            t.attack(&[id]);
            assert_eq!(t.life().1, 39)
        }
        20 | 27 | 77 | 108 | 145 | 152 => {
            t.next();
            t.face(id, row, true);
            match i {
                20 => {
                    t.attack(&[bear]);
                    assert!(t.kw(bear, Keyword::Trample));
                    assert_eq!(t.stats(bear), (3, 2));
                    t.kill(id);
                    assert_eq!(t.stats(bear), (2, 2));
                    assert!(!t.kw(bear, Keyword::Trample))
                }
                27 => {
                    assert_eq!(t.stats(bear), (3, 2));
                    assert_eq!(t.stats(foe), (4, 4));
                    t.kill(id);
                    assert_eq!(t.stats(bear), (2, 2))
                }
                77 | 152 => {
                    let k = if i == 77 {
                        Keyword::Trample
                    } else {
                        Keyword::Haste
                    };
                    assert!(t.kw(wolf, k.clone()) && !t.kw(bear, k.clone()));
                    t.kill(id);
                    assert!(!t.kw(wolf, k))
                }
                108 => {
                    t.activate(id, one(O(target)));
                    moved(&t.g, id, Graveyard);
                    moved(&t.g, target, Graveyard);
                }
                145 => {
                    t.activate(id, no());
                    t.cast("Murder", one(O(id)));
                    assert_eq!(t.g.obj(id).zone, Battlefield);
                    assert_eq!(t.g.obj(id).regen_shields, 0);
                    assert!(t.g.obj(id).tapped)
                }
                _ => unreachable!(),
            }
        }
        _ => unreachable!(),
    }
}
fn extra_blocks(mut t: Table, id: ObjectId) {
    let first = t.foe(ROCK);
    let second = t.foe(BALOTH);
    t.until(|g| matches!(g.pending(), Decision::DeclareAttackers { player: B, .. }));
    t.run(Action::DeclareAttackers {
        attackers: vec![(first, P(A)), (second, P(A))],
    });
    t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { player: A, .. }));
    let bear = t.own(BEAR);
    assert!(t
        .g
        .submit(
            A,
            Action::DeclareBlockers {
                blocks: vec![(bear, first), (bear, second)]
            }
        )
        .is_err());
    t.play(Action::DeclareBlockers {
        blocks: vec![(id, first), (id, second)],
    });
}

fn back_checks(state: &Table, id: ObjectId, i: u64) {
    let mut t = state.clone();
    let no = Choices::default;
    if matches!(i, 19 | 31 | 53 | 57 | 105 | 123 | 151 | 154) {
        if !t.g.attack_candidates().contains(&id) {
            t.next()
        }
        t.attack(&[id]);
        t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
        let x = t.foe(BALOTH);
        let y = t.foe(DRAKE);
        assert!(t.g.can_block(x, id) && t.g.can_block(y, id));
        assert!(t
            .g
            .submit(
                B,
                Action::DeclareBlockers {
                    blocks: vec![(x, id)]
                }
            )
            .is_err());
        t.play(Action::DeclareBlockers {
            blocks: vec![(x, id), (y, id)],
        });
        if i == 154 {
            assert_eq!(t.life().1, 38)
        }
        return;
    }
    match i {
        9 => {
            let x = t.foe(DRAKE);
            t.activate(id, one(O(x)));
            assert_eq!(t.g.obj(x).damage, 1);
            assert!(!t.g.can_block(x, t.own(BEAR)));
            assert!(!t.g.obj(id).tapped)
        }
        14 => {
            t.next();
            let lands = t.board(A, "Island");
            let x = t.foe(BALOTH);
            assert!(t.g.can_block(x, id));
            t.activate(id, sac(&lands[..2]));
            for &l in &lands[..2] {
                moved(&t.g, l, Graveyard);
            }
            assert!(!t.g.can_block(x, id));
            t.next();
            assert!(t.g.can_block(x, id))
        }
        18 => {
            t.next();
            let card = t.g.player(A).hand[0];
            assert!(!t.kw(id, Keyword::Indestructible));
            t.activate(id, discard(card));
            moved(&t.g, card, Graveyard);
            assert!(t.g.obj(id).tapped && t.kw(id, Keyword::Indestructible))
        }
        26 => {
            let bear = t.own(BEAR);
            let ward = |t: &Table| {
                t.g.card_view(bear)
                    .keywords
                    .iter()
                    .any(|k| matches!(k, Keyword::Ward(_)))
            };
            assert!(ward(&t));
            t.cast("Murder", one(O(id)));
            moved(&t.g, id, Exile);
            assert!(!ward(&t))
        }
        42 => {
            assert!(t.g.can_block(id, t.foe(DRAKE)));
            assert!(!t.g.can_block(id, t.foe(BALOTH)))
        }
        48 => {
            assert!(t.g.cant_block(id));
            assert!(!t.g.can_block(t.foe(BALOTH), id));
            t.next();
            t.attack(&[id]);
            t.post();
            assert!(!t.g.card_view(id).back_face)
        }
        52 | 80 => {
            let p = t.stats(id).0;
            t.activate(id, no());
            if i == 52 {
                assert!(t.kw(id, Keyword::FirstStrike));
                assert_eq!(t.stats(id).0, p + 1);
                t.ab(id, 1, no());
                assert_eq!(t.stats(id).0, p + 3);
                assert_eq!(t.stats(t.own(BEAR)), (4, 2));
                assert_eq!(t.stats(t.foe(BALOTH)), (4, 4))
            } else {
                assert_eq!(t.stats(id).0, p + 2)
            }
            t.phase(B, Step::Main1);
            assert_eq!(t.stats(id).0, p)
        }
        58 => {
            assert!(t.g.can_block(t.foe(BALOTH), id));
            assert!(t.g.can_block(t.foe(ROCK), id));
            assert!(!t.g.can_block(t.foe(DRAKE), id))
        }
        61 => mana_output(&mut t, id, true, 2),
        62 => {
            let card = t.find(A, ROCK, Graveyard);
            t.aim = O(card);
            let life = t.life();
            t.attack(&[id]);
            moved(&t.g, card, Exile);
            assert_eq!(t.life(), (life.0 + 1, life.1 - 1));
        }
        63 => {
            t.phase(B, Step::Main1);
            t.me();
            let x = t.foe(BALOTH);
            assert!(!t.g.must_attack(x));
            t.activate(id, no());
            assert!(t.g.must_attack(x));
            assert!(!t.g.must_attack(t.own(BEAR)));
            t.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
            assert!(t
                .g
                .submit(B, Action::DeclareAttackers { attackers: vec![] })
                .is_err())
        }
        65 => {
            let b = t.own(BEAR);
            let mut single = t.clone();
            single.attack(&[b]);
            assert!(!single.g.can_block(single.foe(BALOTH), b));
            t.attack(&[b, t.own(BALOTH)]);
            assert!(t.g.can_block(t.foe(BALOTH), b))
        }
        69 => {
            let x = t.own(BEAR);
            let y = t.own(ROCK);
            t.next();
            t.activate(id, one(O(x)));
            assert_eq!(t.g.obj(id).attached_to, Some(x));
            t.activate(id, one(O(y)));
            assert_eq!(t.stats(x), (2, 2));
            assert_eq!(t.stats(y), (2, 2));
            assert_eq!(t.g.obj(id).attached_to, Some(y));
            t.attack(&[y]);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            t.run(Action::DeclareBlockers {
                blocks: vec![(t.foe(BALOTH), y)],
            });
            t.post();
            moved(&t.g, y, Graveyard);
            assert_eq!(t.g.obj(id).attached_to, None)
        }
        76 | 124 => {
            assert!(!t.g.can_block(t.foe(DRAKE), id));
            assert!(t.g.can_block(t.foe(BALOTH), id))
        }
        77 => {
            let x = t.own(BEAR);
            let n = t.plus(x);
            t.activate(id, one(O(x)));
            assert_eq!(t.plus(x), n + 1)
        }
        81 => {
            t.attack(&[id]);
            assert_eq!(t.token(A, "Insect").len(), 3)
        }
        83 => {
            let x = t.own(BEAR);
            t.attack(&[x]);
            assert_eq!(t.stats(x), (5, 2));
            t.post();
            assert_eq!(t.stats(x), (2, 2))
        }
        85 => {
            t.attack(&[id]);
            t.post();
            assert_eq!(t.g.player(A).pool.total(), 1)
        }
        91 | 132 => {
            let n = t.hand(A);
            t.attack(&[id]);
            if i == 132 {
                assert!(!t.g.can_block(t.foe(BALOTH), id))
            }
            t.post();
            assert_eq!(t.hand(A), n + 1)
        }
        96 => {
            assert!(!t.g.can_block(id, t.foe(BALOTH)))
        }
        108 => {
            let x = t.foe(ROCK);
            t.aim = O(x);
            t.attack(&[id]);
            moved(&t.g, x, Graveyard);
            assert_eq!(t.g.obj(id).zone, Battlefield)
        }
        109 => {
            t.next();
            let n = t.deck(A);
            let h = t.hand(A);
            let d = t.grave(A);
            t.attack(&[id]);
            assert_eq!((t.deck(A), t.hand(A), t.grave(A)), (n - 1, h, d + 1))
        }
        118 | 155 => {
            let x = t.token(A, "Blood");
            let token = if i == 118 {
                t.activate(id, no());
                t.next();
                assert_eq!(t.token(A, "Blood").len(), 1);
                t.token(A, "Blood")[0]
            } else {
                t.next();
                x[0]
            };
            let card = t.g.player(A).hand[0];
            let n = t.hand(A);
            let l = t.deck(A);
            t.activate(token, discard(card));
            moved(&t.g, card, Graveyard);
            assert!(!t.g.battlefield.contains(&token));
            assert_eq!(t.hand(A), n);
            assert_eq!(t.deck(A), l - 1)
        }
        119 => {
            let p = t.stats(id);
            t.cast(ROCK, no());
            assert_eq!(t.stats(id), (p.0 - 1, p.1 - 1))
        }
        120 | 159 => mana_output(&mut t, id, i == 159, 2),
        130 => {
            let p = t.stats(id);
            t.zap(P(B));
            assert_eq!(t.stats(id), (p.0 + 2, p.1 + 2));
            t.phase(B, Step::Main1);
            assert_eq!(t.stats(id), p)
        }
        133 => extra_blocks(t, id),
        141 => {
            let wolf = t.token(A, "Wolf")[0];
            let x = t.foe(ROCK);
            t.activate(id, Choices::targets(vec![vec![O(wolf)], vec![O(x)]]));
            moved(&t.g, x, Graveyard);
            assert_eq!(t.g.obj(wolf).damage, 1);
            t.attack(&[id]);
            assert_eq!(t.token(A, "Wolf").len(), 4)
        }
        147 => assert!(!t.g.can_block(t.foe(ROCK), id)),
        157 => assert!(!t.g.can_block(id, t.foe(BALOTH))),
        _ => (),
    }
}

pub(super) fn boundary(row: &Value, db: &mut CardDb) {
    let i = row["moon"].as_u64().unwrap();
    let name = row["name"].as_str().unwrap();
    let mut scenario = row["fixture"].clone();
    let p = &mut scenario["players"][0];
    p["hand"] = match i {
        157 => serde_json::json!([name, name]),
        148 => serde_json::json!([name, "Murder", SHOCK]),
        33 | 135 => serde_json::json!([name, SHOCK, name]),
        _ => panic!(),
    };
    let mut t = Table::new(
        mtg_engine::scenario::build(db, &serde_json::from_value(scenario).unwrap()).unwrap(),
    );
    let no = Choices::default;
    t.cast(name, no());
    let id = t.own(name);
    match i {
        157 => {
            t.cast(name, no());
            let second = *t.board(A, name).iter().find(|&&x| x != id).unwrap();
            t.next();
            t.activate(id, no());
            let a = t.find(A, ROCK, Exile);
            t.activate(second, no());
            let b = *t.g.player(A).exile.iter().find(|&&x| x != a).unwrap();
            assert_eq!(t.life().0, 36);
            let mut expired = t.clone();
            expired.phase(B, Step::Main1);
            expired.phase(A, Step::Main1);
            for x in [a, b] {
                assert!(!expired
                    .legal(x)
                    .iter()
                    .any(|v| matches!(v, Action::Cast { .. })));
            }
            let play = |t: &mut Table, x| {
                let action = t
                    .legal(x)
                    .into_iter()
                    .find(|v| matches!(v, Action::Cast { .. }))
                    .unwrap();
                t.run(action);
            };
            play(&mut t, b);
            t.face(id, row, false);
            t.face(second, row, true);
            play(&mut t, a);
            t.face(id, row, true);
            t.face(second, row, true);
        }
        148 => {
            let target = t.foe(ROCK);
            t.aim = O(target);
            t.put_on_stack(t.card("Murder"), one(O(id)));
            t.until(|g| {
                matches!(g.pending(), Decision::Priority { player: A })
                    && g.stack
                        .last()
                        .is_some_and(|s| s.source == id && !s.is_spell())
            });
            assert_eq!(t.g.stack.last().unwrap().targets[0], vec![O(target)]);
            t.run(Action::cast(t.card(SHOCK), vec![O(target)]));
            moved(&t.g, target, Graveyard);
            moved(&t.g, id, Graveyard);
            assert!(t.board(A, name).is_empty());
        }
        33 | 135 => {
            t.phase(B, Step::Main1);
            t.face(id, row, false);
            t.me();
            t.zap(P(B));
            t.phase(A, Step::Main1);
            t.face(id, row, i == 135);
            let spell = t.put_on_stack(t.card(name), no());
            t.settle();
            let fresh = moved(&t.g, spell, Battlefield);
            t.face(fresh, row, i == 135);
        }
        _ => panic!(),
    }
}
