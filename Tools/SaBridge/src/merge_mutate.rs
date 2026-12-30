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
                Decision::PickTargets { max: 2, .. } if self.prefer == "twice" => {
                    Action::PickTargets {
                        targets: vec![O(self.foe(BAL)), O(self.foe(DRAKE))],
                    }
                }
                Decision::PickTargets { max, .. } if self.prefer == "ten" && max >= 2 => {
                    let big = O(self.find(A, Graveyard, "Craw Wurm"));
                    let mid = O(self.find(A, Graveyard, BAL));
                    let other = O(self.find(A, Graveyard, DRAKE));
                    assert!(!self.g.pending_targets_ok(&[big, mid, other]));
                    assert!(self.g.pending_targets_ok(&[big, mid]));
                    Action::PickTargets {
                        targets: vec![big, mid],
                    }
                }
                Decision::PickTargets {
                    purpose: Purpose::CastTargets,
                    options,
                    ..
                } if self.prefer == "Shock" && options.contains(&P(B)) => Action::PickTargets {
                    targets: vec![P(B)],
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
    fn spell(&mut self, n: &str, t: Vec<Target>) {
        self.run(Action::cast(self.find(A, Hand, n), t))
    }
    fn kill(&mut self, x: ObjectId) {
        self.spell("Murder", vec![O(x)])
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
use mtg_engine::decision::AltCast;
fn mutate(card: ObjectId, host: ObjectId) -> Action {
    Action::Cast {
        card,
        choices: Choices {
            alt: Some(AltCast::Mutate),
            ..one(O(host))
        },
    }
}
impl Test {
    #[track_caller]
    fn merge(&mut self, spell: ObjectId, host: ObjectId, above: bool) {
        self.play(mutate(spell, host));
        self.until(|g| {
            matches!(
                g.pending(),
                Decision::PickOptions {
                    purpose: Purpose::MutateOver,
                    ..
                }
            )
        });
        self.run(Action::yes(above));
    }
    fn check_parts(&self, host: ObjectId, expected: &[&str]) {
        assert!(self.g.is_on_battlefield(host));
        let parts = self.g.merged_cards(host);
        assert_eq!(
            parts
                .iter()
                .map(|p| p.def.name.as_str())
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(self.g.card_view(host).name, expected[0]);
    }
}
pub(super) fn check(g: Game, row: &Value, db: &mut mtg_engine::CardDb) {
    let i = row["mutate"].as_u64().unwrap();
    let n = row["name"].as_str().unwrap();
    assert_eq!(g.obj(g.player(A).hand[0]).card.name, n);
    // Check both hybrid sides with exact mana and exclude a mismatched color.
    let hybrid = match i {
        2 => Some(["CCBB", "CCGG", "CCUU"]),
        3 => Some(["CCUGG", "CCBGG", "CCWGG"]),
        14 => Some(["CCCRUU", "CCCGUU", "CCCWUU"]),
        16 => Some(["UU", "RR", "WW"]),
        20 => Some(["CCWW", "CCBB", "CCGG"]),
        21 => Some(["CCCCGBB", "CCCCWBB", "CCCCUBB"]),
        26 => Some(["CRR", "CWW", "CUU"]),
        29 => Some(["CCBWW", "CCRWW", "CCGWW"]),
        31 => Some(["CCCGG", "CCCUU", "CCCWW"]),
        32 => Some(["CWRR", "CURR", "CGRR"]),
        _ => None,
    };
    if let Some(prices) = hybrid {
        for (index, price) in prices.into_iter().enumerate() {
            let mut small = row["fixture"].clone();
            let lands = price.chars().map(|c| match c {
                'C' => "Wastes",
                'W' => "Plains",
                'U' => "Island",
                'B' => "Swamp",
                'R' => "Mountain",
                'G' => "Forest",
                _ => unreachable!(),
            });
            small["players"][0]["battlefield"] =
                serde_json::json!(lands.chain([BEAR]).collect::<Vec<_>>());
            let mut game =
                mtg_engine::scenario::build(db, &serde_json::from_value(small).unwrap()).unwrap();
            let h = game.player(A).hand[0];
            let b = *game
                .battlefield
                .iter()
                .find(|&&x| game.obj(x).card.name == BEAR)
                .unwrap();
            assert_eq!(
                game.submit(A, mutate(h, b)).is_ok(),
                index < 2,
                "{n} {price}"
            );
            if index < 2 {
                assert_eq!(
                    game.battlefield
                        .iter()
                        .filter(|&&x| game.obj(x).tapped)
                        .count(),
                    price.len()
                );
            }
        }
    }
    let spec = serde_json::from_value(row["mutate_fixture"].clone()).unwrap();
    let g = mtg_engine::scenario::build(db, &spec).unwrap();
    let mut u = Test {
        g,
        aim: P(B),
        prefer: "",
        yes: true,
    };
    let h = u.find(A, Hand, n);
    let b = u.own(BEAR);
    let m = u.own(MEM);
    let d = u.foe(DRAKE);
    let f = u.foe(BAL);
    let relic = u.foe("Icy Manipulator");
    let mut normal = u.clone();
    normal.spell(n, vec![]);
    let x = normal.face(h, Battlefield, n);
    assert!(normal.g.merged_cards(x).is_empty());
    assert_eq!(normal.g.battlefield.len(), u.g.battlefield.len() + 1);
    assert!(normal.g.summoning_sick_for_abilities(x));
    for invalid in [u.own("Elite Vanguard"), f] {
        let mut v = u.g.clone();
        assert!(v.submit(A, mutate(h, invalid)).is_err());
        assert_eq!(v.obj(h).zone, Hand);
    }
    // If the target is destroyed in response, the spell resolves as a normal creature.
    let mut fallback = u.clone();
    fallback.play(mutate(h, b));
    fallback.kill(b);
    fallback.face(b, Graveyard, BEAR);
    let lone = fallback.face(h, Battlefield, n);
    assert!(fallback.g.merged_cards(lone).is_empty());
    assert_eq!(fallback.stats(lone), normal.stats(x));
    if matches!(i, 8 | 25 | 28) {
        let mut instant = u.clone();
        instant.phase(B, Step::Main1);
        instant.until(|g| g.pending().player() == Some(A));
        instant.merge(h, b, true);
        instant.check_parts(b, &[n, BEAR]);
    }
    if i == 4 {
        let mut battle = normal.clone();
        battle.next();
        battle.attack(&[x]);
        battle.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
        assert!(battle
            .g
            .clone()
            .submit(
                B,
                Action::DeclareBlockers {
                    blocks: vec![(f, x)]
                }
            )
            .is_err());
        battle.play(Action::DeclareBlockers {
            blocks: vec![(f, x), (d, x)],
        });
    }
    let old = u.hand() - 1;
    u.aim = match i {
        // Archipelagore, Dirge Bat, Pouncing Shoreshark, Snapdax, Apex of the Hunt
        0 | 8 | 25 | 29 => O(f),
        11 | 27 | 30 => O(relic),
        2 | 20 => O(u.find(A, Graveyard, DRAKE)),
        16 | 32 => O(u.find(A, Graveyard, "Shock")),
        21 => O(u.find(A, Graveyard, "Craw Wurm")),
        22 => O(u.find(A, Graveyard, "Parcelbeast")),
        _ => P(B),
    };
    u.prefer = match i {
        6 | 18 | 23 => "Forest",
        21 => "ten",
        32 => "Shock",
        _ => "",
    };
    for over in [true, false] {
        let mut t = u.clone();
        t.merge(h, b, over);
        if over {
            t.check_parts(b, &[n, BEAR]);
        } else {
            t.check_parts(b, &[BEAR, n]);
        }
        assert!(!t.g.summoning_sick_for_abilities(b));
        let base = if over { normal.stats(x) } else { (2, 2) };
        let bonus = match i {
            12 => 2,
            33 => 1,
            _ => 0,
        };
        assert_eq!(t.stats(b), (base.0 + bonus, base.1 + bonus));
        for k in normal.g.card_view(x).keywords.iter() {
            assert!(t.g.card_view(b).keywords.contains(k));
        }
        if matches!(i, 0 | 1 | 13 | 15 | 24) && over {
            let mut twice = t.clone();
            let second = twice.find(A, Hand, "Glowstone Recluse");
            twice.prefer = "twice";
            twice.merge(second, b, false);
            twice.check_parts(b, &[n, BEAR, "Glowstone Recluse"]);
            assert_eq!(twice.plus(b), 2);
            match i {
                // Archipelagore
                0 => assert!(twice.tapped(f) && twice.tapped(d)),
                // Auspicious Starrix
                1 => {
                    twice.own(DRAKE);
                    assert_eq!(
                        twice.g.player(A).library.len() + 4,
                        u.g.player(A).library.len()
                    )
                }
                // Huntmaster Liger
                13 => assert_eq!(twice.stats(m), (4, 4)),
                // Insatiable Hemophage
                15 => assert_eq!(twice.life(), (43, 37)),
                _ => {
                    twice.act(b, 0, one(P(B)));
                    assert_eq!(twice.life().1, 38);
                }
            }
        }
        let mut split = t.clone();
        split.kill(b);
        let split_mutation = split.find(A, Graveyard, n);
        let split_host = split.find(A, Graveyard, BEAR);
        assert_eq!(split.g.obj(split_host).moved_from, Some(b));
        let source = split
            .g
            .obj(split_mutation)
            .moved_from
            .expect("merged origin");
        assert_eq!(split.g.obj(source).moved_from, Some(h));
        match i {
            // Archipelagore
            0 => {
                assert!(t.tapped(f));
                t.phase(B, Step::Main1);
                assert!(t.tapped(f));
                t.phase(A, Step::Main1);
                t.phase(B, Step::Main1);
                assert!(!t.tapped(f));
            }
            // Auspicious Starrix
            1 => {
                t.find(A, Exile, "Shock");
                assert_eq!(t.g.battlefield.len(), u.g.battlefield.len() + 1);
                assert_eq!(t.g.player(A).library.len() + 2, u.g.player(A).library.len());
            }
            // Boneyard Lurker
            2 => {
                t.find(A, Hand, DRAKE);
                assert_eq!(t.hand(), old + 1);
            }
            // Brokkos, Apex of Forever
            3 => {
                assert!(t.has(b, Trample));
                let z = split.find(A, Graveyard, n);
                assert!(split.g.clone().submit(A, Action::cast(z, vec![])).is_err());
                let action=split.legal(z).into_iter().find(|a|matches!(a,Action::Cast{choices,..}if choices.alt==Some(AltCast::Mutate))).unwrap();
                split.run(action);
                split.check_parts(m, &[n, MEM]);
            }
            // Cavern Whisperer
            4 => assert_eq!(t.g.player(B).hand.len(), 1),
            // Chittering Harvester
            5 => {
                assert!(t.g.is_on_battlefield(f) ^ t.g.is_on_battlefield(d));
                assert_eq!(t.g.player(B).graveyard.len(), 1);
            }
            // Cloudpiercer
            6 => {
                t.find(A, Graveyard, "Forest");
                assert_eq!(t.hand(), old);
                t.find(A, Hand, "Forest");
            }
            // Cubwarden
            7 => {
                let cats = t.tok("Cat");
                assert_eq!(cats.len(), 2);
                assert!(cats
                    .into_iter()
                    .all(|id| t.stats(id) == (1, 1) && t.has(id, Lifelink)));
            }
            // Dirge Bat, Snapdax, Apex of the Hunt
            8 | 29 => {
                t.face(f, Graveyard, BAL);
                assert_eq!(t.life().0, if i == 29 { 44 } else { 40 });
            }
            // Dreamtail Heron
            9 => assert_eq!(t.hand(), old + 1),
            // Everquill Phoenix
            10 => {
                let feather = *split
                    .g
                    .permanents_of(A)
                    .iter()
                    .find(|&&z| split.g.obj(z).token)
                    .unwrap();
                let phoenix = split.find(A, Graveyard, n);
                split.act(feather, 0, one(O(phoenix)));
                let y = split.face(phoenix, Battlefield, n);
                assert!(split.tapped(y));
            }
            // Gemrazer
            11 => {
                t.face(relic, Graveyard, "Icy Manipulator");
            }
            // Glowstone Recluse, Vulpikeet
            12 | 33 => assert_eq!(t.plus(b), bonus),
            // Huntmaster Liger, Regal Leosaur
            13 | 26 => {
                assert_eq!(t.stats(m), if i == 13 { (2, 2) } else { (3, 2) });
                t.next();
                assert_eq!(t.stats(m), (1, 1));
            }
            // Illuna, Apex of Wishes
            14 => {
                t.find(A, Exile, "Shock");
                t.find(A, Exile, "Forest");
                t.own(DRAKE);
            }
            // Insatiable Hemophage
            15 => assert_eq!(t.life(), (41, 39)),
            // Lore Drakkis
            16 => {
                t.find(A, Hand, "Shock");
                t.find(A, Graveyard, DRAKE);
            }
            // Majestic Auricorn
            17 => assert_eq!(t.life().0, 44),
            // Migratory Greathorn
            18 => {
                assert_eq!(t.g.battlefield.len(), u.g.battlefield.len() + 1);
                assert!(t
                    .g
                    .permanents_of(A)
                    .iter()
                    .any(|&z| !u.g.battlefield.contains(&z) && t.tapped(z)));
            }
            // Mindleecher
            19 => {
                let y = t.find(B, Exile, DRAKE);
                assert!(t.g.exile_card_view(y, A).real_name.is_some());
                assert!(t.g.exile_card_view(y, B).real_name.is_none());
                t.next();
                let a = t
                    .legal(y)
                    .into_iter()
                    .find(|a| matches!(a, Action::Cast { .. }))
                    .unwrap();
                t.run(a);
                t.own(DRAKE);
            }
            // Necropanther
            20 => {
                t.own(DRAKE);
                t.find(A, Graveyard, "Craw Wurm");
            }
            // Nethroi, Apex of Death
            21 => {
                t.own("Craw Wurm");
                t.own(BAL);
                assert_eq!(t.yard(), 1);
                t.find(A, Graveyard, DRAKE);
            }
            // Otrimi, the Ever-Playful
            22 => {
                t.attack(&[b]);
                t.post();
                t.find(A, Hand, "Parcelbeast");
                t.find(A, Graveyard, DRAKE);
            }
            // Parcelbeast
            23 => {
                let z = t.g.battlefield.len();
                t.act(b, 0, free());
                assert!(t.tapped(b));
                assert_eq!(t.g.battlefield.len(), z + 1);
            }
            // Porcuparrot
            24 => {
                t.act(b, 0, one(P(B)));
                assert_eq!(t.life().1, 39);
            }
            // Pouncing Shoreshark
            25 => {
                t.face(f, Hand, BAL);
            }
            // Sawtusk Demolisher
            27 => {
                t.face(relic, Graveyard, "Icy Manipulator");
                assert!(t
                    .g
                    .permanents_of(B)
                    .iter()
                    .any(|&z| t.g.obj(z).token && t.stats(z) == (3, 3)));
            }
            // Sea-Dasher Octopus
            28 => {
                t.attack(&[b]);
                t.post();
                assert_eq!(t.hand(), old + 1);
            }
            // Souvenir Snatcher
            30 => assert_eq!(t.g.obj(relic).controller, A),
            // Trumpeting Gnarr
            31 => {
                assert_eq!(t.tok("Beast").len(), 1);
                assert_eq!(t.stats(t.tok("Beast")[0]), (3, 3));
            }
            // Vadrok, Apex of Thunder
            32 => {
                assert_eq!(t.life().1, 38);
                t.find(A, Graveyard, "Shock");
            }
            _ => unreachable!(),
        }
    }
}
