//! Vanguard rules are exercised in both duel and free-for-all seats.
use mtg_engine::{db::CardLibrary, Action, Decision, Game, ObjectId, PlayerId, Step, Target};
use serde_json::Value;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
use mtg_engine::{
    card::Keyword,
    decision::Opt,
    CardDb, Choices, Event,
    Target::{Object as O, Player as P},
    Zone::{self, *},
};
const BEAR: &str = "Runeclaw Bear";
const BALOTH: &str = "Rumbling Baloth";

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
fn free() -> Choices {
    Choices::default()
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
    optional: bool,
}
impl Table {
    fn new(g: Game) -> Self {
        Self {
            g,
            aim: P(B),
            prefer: "Island",
            optional: true,
        }
    }
    #[track_caller]
    fn play(&mut self, a: Action) -> Vec<Event> {
        if std::env::var_os("V_TRACE").is_some() && !matches!(a, Action::Pass) {
            eprintln!(
                "{} {:?} {:?} <= {:?}",
                self.g.turn,
                self.g.step,
                self.g.pending(),
                a
            );
        }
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
                Decision::Priority { player } if self.g.cast_window().is_some() => {
                    let c = self.g.cast_window().unwrap().card;
                    self.g
                        .legal_actions_of_card(player, c)
                        .into_iter()
                        .find(|a| matches!(a, Action::Cast { .. }))
                        .unwrap_or(Action::Pass)
                }
                Decision::PickNumber {
                    purpose: mtg_engine::decision::Purpose::LoopRepeat,
                    ..
                } => Action::PickNumber { n: 0 },
                Decision::PickNumber { min, max, .. } => Action::PickNumber {
                    n: 3.clamp(min, max),
                },
                Decision::PickOptions { ref options, .. }
                    if options.contains(&Opt::Subtype("Bear".into())) =>
                {
                    Action::PickOptions {
                        picks: vec![options
                            .iter()
                            .position(|o| o == &Opt::Subtype("Bear".into()))
                            .unwrap()],
                    }
                }
                Decision::PickOptions { ref options, .. } if matches!(self.aim,O(id) if options.contains(&Opt::Source(id))) => {
                    Action::PickOptions {
                        picks: vec![options
                            .iter()
                            .position(|o| matches!(o,Opt::Source(id) if self.aim==O(*id)))
                            .unwrap()],
                    }
                }
                Decision::PickTargets { options, .. } if options.contains(&self.aim) => {
                    Action::PickTargets {
                        targets: vec![self.aim],
                    }
                }
                Decision::PickOptions { options, .. } if options == [Opt::Yes, Opt::No] => {
                    Action::yes(self.optional)
                }
                Decision::PickCards {
                    mut options,
                    min,
                    max,
                    ..
                } => {
                    options.sort_by_key(|&id| self.name(id) != self.prefer);
                    options.truncate(if self.optional { max } else { min });
                    Action::PickCards { cards: options }
                }
                _ => {
                    mtg_engine::scenario::default_answer(&self.g)
                        .unwrap_or_else(|| panic!("game over {:?}", self.g.pending()))
                        .1
                }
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
        &self.g.obj(id).def.name
    }
    fn life(&self) -> (i32, i32) {
        (self.g.player(A).life, self.g.player(B).life)
    }
    fn hand(&self, p: PlayerId) -> usize {
        self.g.player(p).hand.len()
    }
    fn deck(&self, p: PlayerId) -> usize {
        self.g.player(p).library.len()
    }
    fn stats(&self, id: ObjectId) -> (i32, i32) {
        let c = self.g.card_view(id);
        (c.power.unwrap(), c.toughness.unwrap())
    }
    fn kw(&self, id: ObjectId, k: Keyword) -> bool {
        self.g.card_view(id).keywords.contains(&k)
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
        self.act(src, 0, c)
    }
    fn act(&mut self, src: ObjectId, index: usize, c: Choices) {
        self.run(Action::Activate {
            source: src,
            index,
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

impl Table {
    fn ki(&self, id: ObjectId) -> i32 {
        self.g.obj(id).counters.values().sum()
    }
    fn blocked(&mut self, attacker: ObjectId, blocker: ObjectId) {
        self.attack(&[attacker]);
        self.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
        self.run(Action::DeclareBlockers {
            blocks: vec![(blocker, attacker)],
        });
    }
    fn auto(&mut self, id: ObjectId) {
        self.auto_idx(id, 0)
    }
    fn auto_idx(&mut self, id: ObjectId, idx: usize) {
        let a = self
            .legal(id)
            .into_iter()
            .find(|a| matches!(a, Action::Activate {index,..} if *index==idx))
            .expect("activation");
        self.run(a);
    }
}

fn sac(c: ObjectId, t: Target) -> Choices {
    Choices {
        sacrifice: vec![c],
        ..one(t)
    }
}
fn library(db: &mut CardDb, names: &[&str]) -> std::sync::Arc<CardLibrary> {
    let texts: Vec<_> = names
        .iter()
        .map(|n| {
            db.script_text(n)
                .unwrap_or_else(|| panic!("missing random fixture {n}"))
        })
        .collect();
    std::sync::Arc::new(CardLibrary::new(CardDb::from_texts(
        texts.iter().map(String::as_str),
    )))
}
impl Table {
    fn tapped(&self) -> usize {
        self.g
            .permanents_of(A)
            .into_iter()
            .filter(|&x| self.g.obj(x).tapped)
            .count()
    }
    fn hit(&self, id: ObjectId) -> i32 {
        self.g.card_view(id).damage
    }
    fn land(&mut self, n: &str) {
        self.run(Action::PlayLand {
            card: self.card(n),
            back: false,
        })
    }
    fn mana(&mut self, id: ObjectId) {
        self.run(Action::ActivateMana {
            source: id,
            index: 0,
            color: None,
        });
    }
    fn attack_me(&mut self, id: ObjectId) {
        self.until(|g| g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. }));
        self.run(Action::DeclareAttackers {
            attackers: vec![(id, P(A))],
        });
        self.phase(B, Step::Main2);
    }
}
pub(super) fn check(db: &mut CardDb, row: &Value, seats: usize) {
    use Keyword::*;
    let name = row["name"].as_str().unwrap();
    let d = db.get(name).unwrap();
    let i = row["index"].as_u64().unwrap();
    let life = 20 + row["life"].as_i64().unwrap() as i32;
    let hand = (7 + row["hand"].as_i64().unwrap()) as usize;
    let mut start = Game::new(seats, 797);
    super::observe_table(&start);
    let ps: Vec<_> = (0..seats).map(|p| PlayerId(p as u8)).collect();
    for &p in &ps {
        for _ in 0..24 {
            start.create_card(
                p,
                db.get(if i == 82 {
                    DRAKE
                } else if i == 38 {
                    BEAR
                } else {
                    "Forest"
                })
                .unwrap(),
                Library,
            );
        }
    }
    let id = start.add_vanguard(A, d.clone());
    assert_eq!(start.obj(id).zone, Command);
    assert_eq!(start.player(A).life, life);
    if i == 10 {
        assert!(start.hand_size_limit(A).is_none());
    }
    start.start(B, 7);
    assert_eq!(start.starting_life(A), life);
    assert_eq!(start.player(A).hand.len(), hand);
    assert_eq!(start.player(B).life, 20);

    // The cleanup limit is the static limit plus the Vanguard modifier.
    let mut cleanup = Game::new(seats, 582);
    super::observe_table(&cleanup);
    cleanup.add_vanguard(A, d.clone());
    for _ in 0..hand + 3 {
        cleanup.create_card(A, db.get("Forest").unwrap(), Hand);
    }
    cleanup.start_at(4, A, Step::End);
    let mut over = Table::new(cleanup);
    over.phase(B, Step::Upkeep);
    assert_eq!(over.hand(A), if i == 10 { hand + 3 } else { hand });
    let mut g = Game::new(seats, 797);
    super::observe_table(&g);
    let id = g.add_vanguard(A, d);
    let mut add = |p, n: &str, z| g.create_card(p, db.get(n).unwrap(), z);
    for &p in &ps {
        for _ in 0..24 {
            add(p, "Forest", Library);
        }
        if p != A {
            add(p, "Island", Hand);
            add(p, SHOCK, Hand);
            add(p, "Mountain", Battlefield);
            add(p, "Mountain", Battlefield);
            add(p, BALOTH, Battlefield);
        }
    }
    let bear = add(A, BEAR, Battlefield);
    let m = add(A, "Mind Stone", Battlefield);
    let forest = add(A, "Forest", Battlefield);
    let dead = add(A, DRAKE, Graveyard);
    let shock = add(A, SHOCK, Hand);
    let mut h = vec![];
    match i {
        0 | 20 | 25 | 61 | 81 | 90 | 92 => h.push(if i == 61 { "Arcbound Worker" } else { DRAKE }),
        8 => {}
        9 => {
            h.extend(["Island", "Sol Ring", BEAR]);
            for &p in &ps[1..] {
                add(p, "Sol Ring", Hand);
                add(p, BEAR, Hand);
            }
        }
        12 | 13 | 33 | 34 | 64 | 86 | 94 | 96 => h.extend([BEAR, BEAR]),
        14 => {
            add(A, "Snow-Covered Island", Battlefield);
        }
        19 => {
            h.extend(["Sharding Sphinx", "Sharding Sphinx"]);
            add(A, "Esper Stormblade", Library);
            add(A, "Esper Stormblade", Library);
            add(A, "Island", Battlefield);
            add(A, "Island", Battlefield);
        }
        21 => {}
        22 => h.push("Colossal Dreadmaw"),
        36 => {
            add(A, "Island", Library);
        }
        37 => {
            add(A, DRAKE, Library);
        }
        38 => {
            add(B, BEAR, Graveyard);
        }
        43 => h.push("Thunder-Thrash Elder"),
        48 => {
            add(A, "Hellspark Elemental", Graveyard);
        }
        51 => h.extend(["Island", BEAR, DRAKE]),
        53 => {
            add(A, "Colossal Dreadmaw", Library);
        }
        63 => h.push("Walking Corpse"),
        67 => {
            add(B, DRAKE, Battlefield);
        }
        70 => {
            add(A, "Glorious Anthem", Battlefield);
            h.extend(["Boomerang", SHOCK]);
        }
        71 | 91 => {
            add(A, "Island", Library);
        }
        72 => {
            add(A, "Bone Saw", Battlefield);
        }
        73 => {
            add(A, "Watchwolf", Battlefield);
        }
        85 | 100 => {
            add(B, BEAR, Battlefield);
        }
        93 => {
            add(B, "Jace Beleren", Battlefield);
        }
        98 => h.extend(["Island", "Island", "Island"]),
        102 => {
            add(A, "Walking Corpse", Library);
            add(A, "Walking Corpse", Battlefield);
        }
        103 => {
            add(B, "Sol Ring", Battlefield);
            add(A, BEAR, Library);
        }
        _ => {}
    }
    for n in h {
        add(A, n, Hand);
    }
    for _ in 0..2 {
        for n in ["Forest", "Mountain", "Swamp", "Island", "Plains"] {
            add(A, n, Battlefield);
        }
    }
    let names: &[&str] = match i {
        12 => &["Forest", "Island", "Mountain", "Swamp", "Plains"],
        40 => &[
            "Revitalize",
            "Opt",
            "Think Twice",
            "Divination",
            "Harmonize",
            "Concentrate",
        ],
        47 => &[BEAR],
        58 => &[DRAKE],
        68 => &["Arrest"],
        86 => &["Muscle Sliver"],
        92 => &["Bone Saw"],
        _ => &[],
    };
    if !names.is_empty() {
        g.set_card_library(library(db, names));
    }
    if i == 70 {
        g.players[0].life = 2;
    }
    g.start_at(4, A, Step::Main1);
    let mut t = Table::new(g);
    let bal = t.foe(BALOTH);

    if std::env::var_os("V_TRACE").is_some() {
        eprintln!("LEGAL {i} {:?}", t.legal(id));
    }
    match i {
        0 => {
            t.cast(DRAKE, free());
            let x = t.own(DRAKE);
            let ks = t.g.card_view(x).keywords;
            assert_eq!(ks.len(), 3, "{ks:?}");
            assert_ne!(ks[1], ks[2]);
            t.next();
            assert_eq!(t.g.card_view(x).keywords, ks);
        }
        1 => {
            t.activate(
                id,
                Choices {
                    x: 2,
                    cost_picks: vec![vec![bear]],
                    ..free()
                },
            );
            moved(&t.g, bear, Hand);
            let count = 24 - t.deck(A);
            assert!(count > 0 && count <= 2);
            assert_eq!(t.hand(A), 2 + count);
        }
        2 => {
            t.aim = O(bear);
            t.phase(A, Step::Upkeep);
            assert_eq!(t.stats(bear), (3, 3));
            assert_eq!(t.ki(bear), 2);
            assert_eq!(t.ki(bal), 0);
        }
        3 => {
            t.activate(id, free());
            assert_eq!(t.hit(bear), 1);
            for &p in &ps {
                assert_eq!(t.g.player(p).life, if p == A { life - 1 } else { 19 });
                if p != A {
                    assert_eq!(t.hit(t.find(p, BALOTH, Battlefield)), 1);
                }
            }
        }
        4 => {
            t.activate(id, free());
            for x in [bear, m, bal] {
                moved(&t.g, x, Graveyard);
            }
            assert_eq!(t.g.obj(forest).zone, Battlefield);
            assert!(t.legal(id).is_empty());
        }
        5 => {
            t.attack_me(bal);
            assert_eq!(t.life().0, life - 4);
            moved(&t.g, bal, Graveyard);
        }
        6 => {
            t.activate(id, sac(m, O(bal)));
            moved(&t.g, m, Graveyard);
            moved(&t.g, bal, Hand);
        }
        7 | 54 => {
            let a = Action::ActivateMana {
                source: forest,
                index: usize::from(i == 7),
                color: Some(mtg_engine::mana::Color::R),
            };
            t.run(a);
            assert_eq!(t.g.player(A).pool.counts(), [0, 0, 0, 1, 0, 0]);
        }
        8 => {
            t.activate(
                id,
                Choices {
                    x: 2,
                    ..sac(m, P(B))
                },
            );
            moved(&t.g, m, Graveyard);
            assert_eq!(t.life().1, 18);
        }
        9 => {
            for (j, n) in ["Island", "Sol Ring", BEAR].into_iter().enumerate() {
                t.act(id, j, free());
                for &p in &ps {
                    let x = t.find(p, n, Battlefield);
                    if j == 0 {
                        assert!(t.g.obj(x).tapped);
                    }
                }
            }
            assert_eq!(t.board(A, BEAR).len(), 2);
        }
        10 => {
            t.activate(id, free());
            assert_eq!(t.hand(A), 4);
            assert!(t.legal(id).is_empty());
            t.next();
            assert_eq!(t.g.turn, 3 + 2 * seats as u32);
        }
        11 | 13 | 29 | 37 | 47 | 57 | 74 | 79 => {
            if i == 47 {
                let mut spell = t.clone();
                spell.g.set_card_library(library(db, &["Explore"]));
                spell.attack(&[bear]);
                spell.post();
                assert_eq!(spell.hand(A), 2);
                assert_eq!(spell.g.land_plays_limit(A), 2);
            }
            t.attack(&[bear]);
            if i == 79 {
                assert!(!t.g.obj(bear).tapped);
            }
            if i == 13 {
                assert_eq!(t.stats(bear), (3, 3));
            }
            if i == 29 {
                assert_eq!(t.stats(bear), (3, 2));
            }
            t.post();
            assert_eq!(
                t.life().1,
                match i {
                    13 | 29 => 17,
                    57 => 16,
                    _ => 18,
                }
            );
            match i {
                11 => assert_eq!(t.life().0, life + 1),
                37 => {
                    t.card(DRAKE);
                }
                47 => {
                    assert_eq!(t.board(A, BEAR).len(), 2);
                    assert!(t.g.obj(t.board(A, BEAR)[1]).token);
                    assert_eq!(t.tapped(), 4);
                }
                74 => {
                    let dr = t.token(A, "Dragon");
                    assert_eq!(dr.len(), 1);
                    assert_eq!(t.stats(dr[0]), (5, 5));
                    assert!(t.kw(dr[0], Flying));
                }
                _ => {}
            }
        }
        12 => {
            let c = t.card(BEAR);
            t.auto(c);
            let h = moved(&t.g, c, Battlefield);
            assert_eq!(t.g.card_view(h).name, "Forest");
            t.mana(h);
            assert_eq!(t.g.player(A).pool.counts()[4], 1);
        }
        14 | 83 => {
            let n = if i == 14 { 3 } else { 5 };
            t.activate(id, one(O(bear)));
            assert_eq!(t.stats(bear), (n, n));
            t.phase(B, Step::Main1);
            assert_eq!(t.stats(bear), (2, 2));
        }
        15 => {
            for n in 1..=5 {
                t.activate(id, one(O(bear)));
                assert_eq!(
                    t.g.card_view(bear)
                        .keywords
                        .iter()
                        .filter(|k| matches!(k, Protection(_)))
                        .count(),
                    n
                );
            }
            t.next();
            assert!(t.g.card_view(bear).keywords.is_empty());
        }
        16 | 89 => {
            t.activate(id, one(O(bear)));
            t.cast(SHOCK, one(O(bear)));
            assert_eq!(t.hit(bear), 1);
            assert_eq!(t.life().0, life - i32::from(i == 16));
        }
        17 => {
            for &p in ps.iter().skip(1).chain([&A]) {
                t.phase(p, Step::Main1);
                assert_eq!(t.g.player(p).pool.counts(), [0, 0, 0, 0, 2, 0]);
            }
        }
        18 => {
            let mut s = Table::new(start);
            s.phase(A, Step::Main1);
            let e = s.token(A, "Elf");
            assert_eq!(e.len(), 1);
            assert_eq!(s.stats(e[0]), (1, 1));
            s.mana(e[0]);
            assert_eq!(s.g.player(A).pool.counts()[4], 1);
        }
        19 => {
            let x = t.find(A, "Esper Stormblade", Library);
            t.cast("Sharding Sphinx", free());
            let s = t.g.obj(x).moved_to.unwrap();
            moved(&t.g, s, Battlefield);
            assert_eq!(t.tapped(), 6);
            t.cast("Sharding Sphinx", free());
            assert_eq!(t.board(A, "Esper Stormblade").len(), 1);
            assert_eq!(t.deck(A), 25);
        }
        20 => {
            t.cast(DRAKE, free());
            let x = t.token(A, "Saproling");
            assert_eq!(x.len(), 1);
            assert_eq!(t.stats(x[0]), (1, 1));
        }
        21 => {
            assert!(t.kw(bear, Hexproof));
            assert!(!t.kw(bal, Hexproof));
            t.phase(B, Step::Main1);
            let s = t.find(B, SHOCK, Hand);
            assert!(t
                .g
                .check_action(B, &Action::cast(s, vec![O(bear)]))
                .is_err());
            assert!(t.g.check_action(B, &Action::cast(s, vec![O(bal)])).is_ok());
        }
        22 => {
            let c = t.card("Colossal Dreadmaw");
            let a = t
                .legal(c)
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..}if choices.alt.is_some()))
                .unwrap();
            t.run(a);
            t.own("Colossal Dreadmaw");
            assert_eq!(t.tapped(), 5);
        }
        23 | 31 | 75 | 97 | 104 => {
            t.cast(SHOCK, one(O(bear)));
            match i {
                23 => assert_eq!(t.life(), (life + 1, 19)),
                31 => assert_eq!(t.hand(B), 1),
                75 => assert_eq!(t.hand(A), 1),
                97 => {
                    let x = t.token(A, "Spirit");
                    assert_eq!(x.len(), 1);
                    assert!(t.kw(x[0], Flying));
                }
                _ => {
                    assert_eq!(t.name(*t.g.player(A).library.last().unwrap()), BEAR);
                }
            }
        }
        24 => {
            let c = Choices {
                x: 1,
                ..one(O(bear))
            };
            t.activate(id, c.clone());
            assert_eq!(t.stats(bear), (3, 3));
            assert!(t
                .g
                .check_action(
                    A,
                    &Action::Activate {
                        source: id,
                        index: 0,
                        choices: c
                    }
                )
                .is_err());
        }
        25 => {
            t.aim = O(bal);
            t.cast(DRAKE, free());
            assert!(t.hit(bal) > 0 || t.g.obj(bal).zone == Gone);
        }
        26 => {
            let mut outcomes = [false; 2];
            for seed in 0..16 {
                let mut s = Game::new(seats, seed);
                super::observe_table(&s);
                s.add_vanguard(A, db.get(name).unwrap());
                for &p in &ps {
                    s.create_card(p, db.get("Forest").unwrap(), Library);
                }
                s.start_at(4, A, Step::Main2);
                let mut probe = Table::new(s);
                probe.until(|g| g.turn > 4 && quiet(g));
                assert_eq!(probe.g.turn, 5);
                assert!([A, B].contains(&probe.g.active));
                outcomes[usize::from(probe.g.active == A)] = true;
                if outcomes == [true, true] {
                    break;
                }
            }
            assert_eq!(outcomes, [true, true]);
            t.phase(A, Step::Main1);
            t.next();
            assert!(!t.g.permanents_of(A).contains(&bear));
            t.next();
            assert!(t.g.permanents_of(A).contains(&bear));
        }
        27 | 76 => {
            t.next();
            assert_eq!(t.hand(A), 3);
            assert_eq!(t.life().0, life - i32::from(i == 76));
        }
        28 => {
            t.activate(id, one(O(dead)));
            moved(&t.g, dead, Hand);
            assert_eq!(t.tapped(), 3);
        }
        30 => {
            t.blocked(bear, bal);
            t.post();
            moved(&t.g, bal, Graveyard);
        }
        32 => {
            t.activate(id, one(O(dead)));
            assert_eq!(t.life().0, life - 1);
            let a = t
                .legal(dead)
                .into_iter()
                .find(|x| matches!(x, Action::Cast { .. }))
                .unwrap();
            t.play(a);
            let s = moved(&t.g, dead, Stack);
            t.until(|g| g.stack.len() == 1 && matches!(g.pending(), Decision::Priority { .. }));
            assert!(t.g.characteristics(s).types.has_subtype("Zombie"));
            assert!(t.g.characteristics(s).types.has_subtype("Knight"));
            assert!(!t.g.characteristics(s).types.has_subtype("Drake"));
            assert_eq!(
                t.g.characteristics(s).colors,
                vec![mtg_engine::mana::Color::B]
            );
            t.settle();
            let x = t.own(DRAKE);
            for k in ["Zombie", "Knight"] {
                assert!(t.g.characteristics(x).types.has_subtype(k));
            }
            t.cast(SHOCK, one(O(x)));
            moved(&t.g, x, Exile);
        }
        33 | 34 | 63 => {
            t.cast(if i == 63 { "Walking Corpse" } else { BEAR }, free());
            assert_eq!(t.tapped(), 1);
            if i == 34 {
                t.cast(BEAR, free());
                assert_eq!(t.tapped(), 3);
                t.phase(B, Step::Main1);
                let s = t.find(B, SHOCK, Hand);
                t.run(Action::cast(s, vec![P(A)]));
                assert_eq!(
                    t.g.permanents_of(B)
                        .iter()
                        .filter(|&&x| t.g.obj(x).tapped)
                        .count(),
                    2
                );
            }
        }
        35 => {
            t.activate(id, sac(bear, O(dead)));
            moved(&t.g, bear, Graveyard);
            moved(&t.g, dead, Battlefield);
        }
        36 => {
            let count = t.g.permanents_of(A).len();
            t.phase(A, Step::Upkeep);
            assert_eq!(t.deck(A), 24);
            assert_eq!(t.g.permanents_of(A).len(), count + 1);
        }
        38 => {
            let mut s = Table::new(start);
            s.phase(B, Step::Main1);
            assert_eq!(s.g.player(B).graveyard.len(), 1);
            let c = t.find(B, BEAR, Graveyard);
            t.activate(id, Choices { x: 2, ..one(O(c)) });
            assert_eq!(t.g.obj(moved(&t.g, c, Battlefield)).controller, A);
            assert_eq!(t.life().0, life - 2);
        }
        39 => {
            t.activate(id, Choices { x: 5, ..one(P(B)) });
            assert!((15..20).contains(&t.life().1));
            assert!(t.legal(id).is_empty());
        }
        40 => {
            let mut instant = t.clone();
            instant.prefer = "Revitalize";
            instant.auto_idx(id, 0);
            assert_eq!(instant.life().0, life + 3);
            assert_eq!(instant.hand(A), 1);
            assert_eq!(instant.tapped(), 3);
            t.prefer = "Harmonize";
            t.auto_idx(id, 1);
            assert_eq!(t.hand(A), 3);
            assert_eq!(t.tapped(), 3);
        }
        41 => {
            assert!(t.g.is_creature(m));
            assert_eq!(t.stats(m), (2, 2));
            t.attack(&[m]);
            t.post();
            assert_eq!(t.life().1, 18);
        }
        42 => {
            t.phase(A, Step::Upkeep);
            assert_eq!(
                t.g.permanents_of(A)
                    .iter()
                    .filter(|&&x| t.g.obj(x).owner == B)
                    .count(),
                1
            );
            assert_eq!(
                t.g.permanents_of(B)
                    .iter()
                    .filter(|&&x| t.g.obj(x).owner == A)
                    .count(),
                1
            );
        }
        43 => {
            t.prefer = BEAR;
            t.cast("Thunder-Thrash Elder", free());
            moved(&t.g, bear, Graveyard);
            let x = t.token(A, "Ooze");
            assert_eq!(x.len(), 1);
            assert_eq!(t.stats(x[0]), (2, 2));
        }
        44 | 105 => {
            t.activate(id, sac(m, O(bear)));
            moved(&t.g, m, Graveyard);
            t.cast(SHOCK, one(O(bear)));
            assert!(t.g.obj(bear).tapped);
            assert_eq!(t.hit(bear), 0);
            assert!(t.g.battlefield.contains(&bear));
        }
        45 => {
            assert!(t.kw(bear, Shadow));
            assert!(!t.g.can_block(bal, bear));
            assert!(!t.g.can_block(bear, bal));
        }
        46 => {
            t.cast(SHOCK, one(P(B)));
            assert_eq!(t.life().1, 16);
            t.phase(A, Step::End);
            for &p in &ps[1..] {
                assert_eq!(t.hand(p), 1);
            }
        }
        48 => {
            let h = t.find(A, "Hellspark Elemental", Graveyard);
            t.auto(h);
            let x = t.own("Hellspark Elemental");
            assert_eq!(t.stats(x), (6, 1));
            t.phase(A, Step::End);
            t.find(A, "Hellspark Elemental", Library);
        }
        49 => {
            let mut s = Table::new(start);
            s.phase(A, Step::Main1);
            assert_eq!(s.life().0, life - 3);
            assert_eq!(s.hand(A), hand + 1);
            assert_eq!(s.g.cards_drawn_this_turn(A), 0);
        }

        50 | 80 => {
            assert_eq!(t.stats(bear), if i == 50 { (3, 2) } else { (2, 4) });
            assert_eq!(t.stats(bal), (4, 4));
        }
        51 => {
            t.activate(
                id,
                Choices {
                    cost_picks: vec![vec![bear], vec![shock]],
                    ..one(O(bear))
                },
            );
            assert_eq!(t.stats(bear), (5, 5));
            assert!(t.g.obj(bear).tapped);
            moved(&t.g, shock, Graveyard);
            t.phase(B, Step::Main1);
            assert_eq!(t.stats(bear), (2, 2));
        }
        52 => {
            t.activate(id, free());
            let ts: Vec<_> =
                t.g.permanents_of(A)
                    .into_iter()
                    .filter(|&x| t.g.obj(x).token)
                    .collect();
            assert_eq!(ts.len(), 1);
            let x = ts[0];
            let sub = match t.stats(x) {
                (2, 2) => "Wolf",
                (2, 3) => "Antelope",
                (3, 2) => {
                    assert!(t.kw(x, Shroud));
                    "Cat"
                }
                (4, 4) => {
                    assert!(t.kw(x, Trample));
                    "Rhino"
                }
                _ => panic!(),
            };
            assert!(t.g.characteristics(x).types.has_subtype(sub));
        }
        53 => {
            t.phase(A, Step::Upkeep);
            t.card("Colossal Dreadmaw");
            assert_eq!(t.deck(A), 24);
        }
        55 => {
            t.activate(bear, one(O(bal)));
            assert_eq!(t.stats(bear), (3, 3));
            assert_eq!(t.stats(bal), (3, 3));
            assert!(t.g.obj(bear).tapped);
            t.phase(B, Step::Main1);
            assert_eq!(t.stats(bear), (3, 3));
            assert_eq!(t.stats(bal), (4, 4));
        }
        56 => {
            t.activate(id, Choices { x: 5, ..free() });
            assert_eq!(t.stats(bear), (5, 5));
            assert!(t.kw(bear, Changeling));
            t.next();
            assert_eq!(t.stats(bear), (2, 2));
        }
        58 => {
            t.activate(
                id,
                Choices {
                    x: 3,
                    discard: vec![shock],
                    ..free()
                },
            );
            moved(&t.g, shock, Graveyard);
            let x = t.token(A, "Drake");
            assert_eq!(x.len(), 1);
            assert!(t.kw(x[0], Flying));
            assert_eq!(t.g.mana_value_of(x[0]), 3);
            assert!(t.legal(id).is_empty());
        }
        59 => {
            let amount = t.g.permanents_of(A).len();
            t.phase(A, Step::Upkeep);
            assert_eq!(t.life().0, life - amount as i32);
        }
        60 => {
            assert_eq!(t.stats(bear), (3, 2));
            t.cast(SHOCK, one(P(B)));
            assert_eq!(t.stats(bear), (2, 2));
        }
        61 => {
            t.cast("Arcbound Worker", free());
            assert_eq!(t.stats(t.own("Arcbound Worker")), (1, 1));
            assert_eq!(t.life().1, 19);
        }
        62 => {
            t.phase(A, Step::End);
            assert_eq!(t.ki(id), 1);
            assert_eq!(t.life().0, life - 1);
            assert_eq!(t.hand(A), 2);
            t.next();
            assert_eq!(t.hand(A), 2);
            t.phase(A, Step::End);
            assert_eq!(t.ki(id), 2);
            assert_eq!(t.hand(A), 4);
            assert_eq!(t.life().0, life - 3);
        }
        64 | 94 => {
            t.cast(BEAR, free());
            let new = t.board(A, BEAR)[1];
            assert!(t.kw(new, Haste));
            t.attack(&[new]);
            t.post();
            assert_eq!(t.life().1, 18);
            if i == 64 {
                t.phase(A, Step::Upkeep);
                assert_eq!(t.board(A, BEAR).len(), 1);
                assert_eq!(t.hand(A), 3);
            }
        }
        65 => {
            t.attack(&[bear]);
            assert!(t.g.obj(bear).tapped);
            t.activate(id, one(O(bear)));
            assert!(!t.g.obj(bear).tapped);
            t.post();
            assert_eq!(t.life().1, 20);
        }
        66 => {
            t.next();
            assert_eq!(t.g.player(A).pool.counts(), [0, 0, 0, 0, 0, 2]);
        }
        67 => {
            assert!(t.kw(bear, Reach));
            assert!(t.g.can_block(bear, t.foe(DRAKE)));
        }
        68 => {
            t.activate(id, free());
            for &p in &ps[1..] {
                let x = t.find(p, BALOTH, Battlefield);
                assert!(t.g.cant_block(x));
                t.phase(p, Step::Main1);
                assert!(!t.g.attack_candidates().contains(&x));
                assert!(t.g.battlefield.iter().any(|&z| t.g.obj(z).token
                    && t.g.obj(z).attached_to == Some(x)
                    && t.g.card_view(z).name == "Arrest"));
            }
        }
        69 => {
            let mut attack = t.clone();
            attack.act(id, 1, one(O(bear)));
            attack.blocked(bear, bal);
            attack.post();
            moved(&attack.g, bal, Graveyard);
            t.phase(B, Step::Main1);
            t.me();
            t.activate(id, free());
            t.attack_me(bal);
            moved(&t.g, bal, Graveyard);
            assert_eq!(t.life().0, life - 5);
        }
        70 => {
            t.cast(SHOCK, one(P(A)));
            assert!(!t.g.player(A).lost);
            assert_eq!(t.life().0, 0);
            let anthem = t.own("Glorious Anthem");
            t.put_on_stack(t.card("Boomerang"), one(O(anthem)));
            t.until(|g| g.player(A).lost);
            assert!(t.g.player(A).lost);
        }
        71 => {
            t.phase(A, Step::Upkeep);
            t.find(A, "Island", Graveyard);
            assert_eq!(t.deck(A), 24);
        }
        72 => {
            assert_eq!(t.stats(bear), (2, 3));
            t.activate(t.own("Bone Saw"), one(O(bear)));
            assert_eq!(t.stats(bear), (4, 3));
            assert!(t.kw(bear, FirstStrike));
        }
        73 => {
            assert_eq!(t.stats(bear), (3, 3));
            assert_eq!(t.stats(t.own("Watchwolf")), (5, 5));
            assert_eq!(t.stats(bal), (4, 4));
        }
        77 => {
            t.phase(A, Step::Upkeep);
            for &p in &ps[1..] {
                assert_eq!(t.g.player(p).life, 19);
            }
            assert_eq!(t.life().0, life);
        }
        78 => {
            t.prefer = BEAR;
            t.activate(id, one(O(bal)));
            assert_eq!(t.g.card_view(bear).name, BEAR);
            assert_eq!(t.stats(bear), (4, 4));
        }
        81 => {
            t.cast(DRAKE, free());
            assert_eq!(t.life().0, life + 2);
            t.cast(SHOCK, one(P(B)));
            assert_eq!(t.life(), (life + 4, 18));
        }
        82 => {
            let mut t = Table::new(start);
            t.phase(B, Step::Main1);
            let c = t.card(DRAKE);
            assert!(t.g.characteristics(c).types.has_subtype("Bear"));
            assert!(t.g.characteristics(c).types.has_subtype("Drake"));
        }
        84 => {
            t.mana(forest);
            assert_eq!(t.g.player(A).pool.counts(), [0, 0, 0, 0, 2, 0]);
        }
        85 => {
            t.attack(&[bear]);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            assert!(t
                .g
                .clone()
                .submit(B, Action::DeclareBlockers { blocks: vec![] })
                .is_err());
            t.run(Action::DeclareBlockers {
                blocks: vec![(bal, bear)],
            });
            t.activate(id, one(O(bal)));
            moved(&t.g, bal, Exile);
        }
        86 => {
            let z = t.put_on_stack(t.card(BEAR), free());
            t.settle();
            moved(&t.g, z, Exile);
            let xs = t.token(A, "Sliver");
            assert_eq!(xs.len(), 1);
            assert_eq!(t.g.mana_value_of(xs[0]), 2);
        }
        87 => {
            t.activate(id, free());
            let xs = t.token(A, "Sliver");
            assert_eq!(xs.len(), 1);
            assert_eq!(t.stats(xs[0]), (1, 1));
        }
        88 => {
            for &p in &ps[1..] {
                assert!(t.g.stx_hand_visible(p, A));
                assert!(!t.g.stx_hand_visible(A, p));
                assert_eq!(
                    t.g.view_for(A).seats[p.0 as usize]
                        .hand
                        .as_ref()
                        .unwrap()
                        .len(),
                    2
                );
            }
        }
        90 => {
            let mut no = t.clone();
            no.optional = false;
            no.cast(DRAKE, free());
            assert_eq!(no.hand(A), 1);
            t.cast(DRAKE, free());
            assert_eq!(t.hand(A), 2);
            assert_eq!(t.tapped(), 4);
        }
        91 => {
            t.next();
            assert_eq!(t.hand(A), 2);
            assert_eq!(t.g.cards_drawn_this_turn(A), 2);
            assert_eq!(t.name(t.g.player(A).library[0]), "Island");
        }
        92 => {
            t.cast(DRAKE, free());
            let z = t.own(DRAKE);
            let eq = t.token(A, "Equipment");
            assert_eq!(eq.len(), 1);
            assert_eq!(t.g.obj(eq[0]).attached_to, Some(z));
            assert_eq!(t.stats(z), (3, 2));
        }
        93 => {
            t.attack(&[bear]);
            t.post();
            t.phase(B, Step::Main1);
            t.me();
            t.prefer = BALOTH;
            t.aim = O(bal);
            let mut pw = t.clone();
            let jace = t.foe("Jace Beleren");
            assert_eq!(pw.ki(jace), 3);
            pw.activate(id, one(O(jace)));
            pw.attack_me(bal);
            assert_eq!(pw.ki(jace), 1);
            assert_eq!(pw.life(), (life - 2, 18));
            t.activate(id, one(P(B)));
            t.attack_me(bal);
            assert_eq!(t.life(), (life - 2, 16));
        }
        95 => {
            t.activate(id, sac(bear, P(B)));
            moved(&t.g, bear, Graveyard);
            assert_eq!(t.life().1, 19);
        }
        96 => {
            t.phase(B, Step::Main1);
            t.cast(BEAR, free());
            assert_eq!(t.board(A, BEAR).len(), 2);
            assert_eq!(t.g.active, B);
        }
        98 => {
            assert_eq!(t.g.land_plays_limit(A), 2);
            t.land("Island");
            t.land("Island");
            assert!(t
                .g
                .clone()
                .submit(
                    A,
                    Action::PlayLand {
                        card: t.card("Island"),
                        back: false
                    }
                )
                .is_err());
        }
        99 => {
            let mut pay = t.clone();
            pay.activate(id, free());
            for &p in &ps {
                assert_eq!(pay.g.player(p).life, t.g.player(p).life - 2);
            }
            t.optional = false;
            t.activate(id, free());
            for &p in &ps {
                assert_eq!(t.hand(p), if p == A { 2 } else { 3 });
            }
        }
        100 => {
            assert!(t.kw(bear, Menace));
            t.phase(B, Step::Main1);
            let extra = t.foe(BEAR);
            t.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.run(Action::DeclareAttackers {
                attackers: vec![(bal, P(A)), (extra, P(A))],
            });
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { player: A, .. }));
            t.run(Action::DeclareBlockers {
                blocks: vec![(bear, bal), (bear, extra)],
            });
            t.phase(B, Step::Main2);
            assert_eq!(t.life().0, life);
        }
        101 => {
            t.activate(id, one(P(B)));
            assert_eq!(t.life().1, 19);
            assert_eq!(t.tapped(), 3);
        }
        102 => {
            assert_eq!(
                t.g.view_for(B).seats[0].library_top.as_ref().unwrap().name,
                "Walking Corpse"
            );
            let x = t.own("Walking Corpse");
            assert_eq!(t.stats(x), (4, 3));
            t.next();
            assert_eq!(t.stats(x), (2, 2));
        }
        103 => {
            let x = t.foe("Sol Ring");
            t.activate(id, sac(bear, O(x)));
            moved(&t.g, bear, Graveyard);
            moved(&t.g, x, Graveyard);
            t.card(BEAR);
        }

        _ => panic!("missing {i}"),
    }
}
