//! Real casts, triggers, attacks and activations for rebalanced creatures.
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
    scry: usize,
    mode: usize,
    optional: bool,
}
impl Table {
    fn new(g: Game) -> Self {
        Self {
            g,
            aim: P(B),
            prefer: "",
            scry: 0,
            mode: 0,
            optional: true,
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

            if let Decision::Arrange {
                purpose: Purpose::Scry,
                cards,
                ..
            } = self.g.pending()
            {
                self.scry += cards.len()
            }
            let a = match self.g.pending() {
                Decision::PickOptions {
                    purpose: Purpose::ChooseDungeon,
                    options,
                    ..
                } => Action::PickOptions {
                    picks: vec![options
                        .iter()
                        .position(|x| matches!(x,Opt::CardName(n) if n=="Tomb of Annihilation"))
                        .unwrap()],
                },
                Decision::PickTargets {
                    purpose: Purpose::CastTargets,
                    options,
                    ..
                } if options.contains(&P(B)) => Action::PickTargets {
                    targets: vec![P(B)],
                },
                Decision::PickTargets { options, .. } if options.contains(&self.aim) => {
                    Action::PickTargets {
                        targets: vec![self.aim],
                    }
                }
                Decision::PickOptions {
                    purpose: Purpose::TriggerMode,
                    ..
                } => Action::PickOptions {
                    picks: vec![self.mode],
                },
                Decision::PickOptions { options, .. } if options == [Opt::Yes, Opt::No] => {
                    Action::yes(self.optional)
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
                        Purpose::CastCard => max,
                        Purpose::ChooseCard
                        | Purpose::Discard
                        | Purpose::CopyChoice
                        | Purpose::Search
                        | Purpose::Surveil
                        | Purpose::Dig => max,
                        _ => {
                            if self.optional {
                                max
                            } else {
                                min
                            }
                        }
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
        &self.g.obj(id).def.name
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

const ELF: &str = "Llanowar Elves";
const GEAR: &str = "Bonesplitter";
const BOLT: &str = "Lightning Bolt";
impl Table {
    fn auto(&mut self, id: ObjectId) {
        let a = self
            .legal(id)
            .into_iter()
            .find(|a| matches!(a, Action::Activate { .. }))
            .unwrap_or_else(|| panic!("No activation {} {:?}", self.name(id), self.legal(id)));
        self.run(a)
    }
    fn mana(&mut self, id: ObjectId, index: usize) -> u32 {
        let a = self
            .g
            .legal_mana_actions(A, &|o| o == id)
            .into_iter()
            .find(|a| matches!(a,Action::ActivateMana{index:j,..}if *j==index))
            .unwrap();
        let before = self.g.player(A).pool.total();
        self.run(a);
        self.g.player(A).pool.total() - before
    }
    fn subtype(&self, id: ObjectId, s: &str) -> bool {
        self.g.characteristics(id).types.has_subtype(s)
    }
    fn tok(&self, s: &str) -> ObjectId {
        let ids = self.token(A, s);
        assert_eq!(ids.len(), 1, "{s}");
        ids[0]
    }
    fn check_token(&self, s: &str, p: i32, t: i32) -> ObjectId {
        let id = self.tok(s);
        assert_eq!(self.stats(id), (p, t));
        id
    }
    fn energy(&self) -> i32 {
        self.g.player(A).counters.values().sum()
    }
    fn stab(&mut self, id: ObjectId) {
        self.cast(BOLT, one(O(id)))
    }
    fn equip(&mut self, e: ObjectId, id: ObjectId) {
        let action = self
            .legal(e)
            .into_iter()
            .find(
                |a| matches!(a,Action::Activate{choices,..} if choices.targets==vec![vec![O(id)]]),
            )
            .unwrap();
        self.run(action);
        assert_eq!(self.g.obj(e).attached_to, Some(id))
    }
}
pub(super) fn check(g: Game, row: &Value, _db: &mut CardDb) {
    use Keyword::*;
    let n = row["name"].as_str().unwrap();
    let i = row["dawn"].as_u64().unwrap();
    let mut t = Table::new(g);
    if matches!(i, 0 | 5 | 9 | 47 | 58 | 59 | 60) {
        // Simultaneous same-name copies isolate legend choices from ETB triggers.
        let setup = serde_json::from_value(serde_json::json!({"name":n,"players":[
        {"battlefield":[n,n],"library":["Forest"]},{"battlefield":[n],"library":["Forest"]}],
        "start":{"turn":4,"active":0,"phase":"main1"}}))
        .unwrap();
        let mut dup = mtg_engine::scenario::build(_db, &setup).unwrap();
        let pair = [dup.battlefield[0], dup.battlefield[1]];
        let other = dup.battlefield[2];
        if matches!(dup.pending(), Decision::Priority { .. }) {
            dup.submit(A, Action::Pass).unwrap();
        }
        let Decision::PickCards {
            player: A,
            purpose: Purpose::LegendKeep,
            options,
            ..
        } = dup.pending()
        else {
            panic!("{:?}", dup.pending())
        };
        assert_eq!(options.len(), 2);
        for j in 0..=1 {
            let mut h = dup.clone();
            h.submit(
                A,
                Action::PickCards {
                    cards: vec![pair[j]],
                },
            )
            .unwrap();
            assert!(h.battlefield.contains(&pair[j]) && h.battlefield.contains(&other));
            moved(&h, pair[1 - j], Graveyard);
        }
    }

    let (card, bear, foe, drake) = (t.card(n), t.own(BEAR), t.foe(BALOTH), t.foe(DRAKE));
    assert_eq!(t.g.player(A).hand[0], card);
    let mut b = t.clone();
    t.aim = if matches!(i, 13 | 26 | 43 | 53) {
        O(drake)
    } else {
        O(bear)
    };
    if i == 57 {
        t.aim = O(t.own(GEAR))
    }
    if i == 22 {
        t.cast(SHOCK, one(P(B)))
    }
    if i == 47 {
        t.prefer = ELF
    }
    let before = t.tapped();
    let mut c = free();
    if i == 18 {
        c.cost_picks = vec![vec![t.find(A, ELF, Graveyard)]]
    }
    if i == 41 {
        c.kicked = true
    }
    t.cast(n, c);
    if i == 0 {
        assert_eq!(
            t.g.seat_markers(A).dungeon.unwrap().0,
            "Tomb of Annihilation"
        );
        t.card(n);
        for _ in 0..4 {
            if t.g.dungeons_completed(A) > 0 {
                break;
            }
            t.next();
            t.cast(n, free());
            t.card(n);
        }
        assert_eq!(t.g.dungeons_completed(A), 1);
        t.next();
        t.cast(n, free());
    }
    let id = t.own(n);
    let cast_cost = t.tapped() - before;
    if matches!(i, 19 | 34 | 52) {
        let mut f = b.clone();
        f.phase(B, Step::Main1);
        f.me();
        f.cast(n, free());
        f.own(n);
    }
    match i {
        0 => {
            t.next();
            t.attack(&[id]);
            t.check_token("Zombie", 2, 2);
        }
        1 | 4 | 30 | 53 => {
            t.next();
            let mut pair = t.clone();
            pair.attack(&[id, bear]);
            let baseline = pair.stats(id);
            t.prefer = "Island";
            t.attack(&[id]);
            match i {
                1 => {
                    assert_eq!(t.hand(A), pair.hand(A));
                    assert_eq!(t.name(t.g.player(A).library[0]), "Island");
                    assert_ne!(t.g.player(A).library[0], pair.g.player(A).library[0]);
                }
                4 | 30 => {
                    assert_eq!(
                        t.stats(id),
                        (baseline.0 + 1, baseline.1 + i32::from(i == 30))
                    );
                    t.phase(B, Step::Main1);
                    assert_eq!(t.stats(id), baseline);
                }
                _ => {
                    assert!(t.g.obj(drake).tapped && !pair.g.obj(drake).tapped);
                }
            }
        }
        2 => {
            t.next();
            let grave = t.find(A, SHOCK, Graveyard);
            t.attack(&[id]);
            moved(&t.g, grave, Library);
            assert_eq!(t.g.player(A).exile.len(), 2);
            t.post();
            assert!(t.g.player(A).exile.iter().any(|&z| !t.legal(z).is_empty()));
            t.next();
            assert!(t.g.player(A).exile.iter().all(|&z| t.legal(z).is_empty()));
        }
        3 | 28 => {
            assert!(!t.kw(id, Menace));
            let base = t.stats(id);
            t.equip(t.own(GEAR), id);
            assert_eq!(t.kw(id, Menace), i == 3);
            assert_eq!(
                t.stats(id),
                (base.0 + 2, base.1 + if i == 28 { 2 } else { 0 })
            );
            t.equip(t.own(GEAR), bear);
            assert_eq!(t.stats(id), base);
            assert!(!t.kw(id, Menace));
            t.play(Action::Pass);
            t.play(Action::cast(t.find(B, SHOCK, Hand), vec![O(id)]));
            assert_eq!(t.g.stack.len(), 2);
            t.optional = false;
            t.settle();
            assert!(t.g.battlefield.contains(&id));
        }
        5 => {
            t.next();
            let rock = t.own(ROCK);
            let forest = t.own("Forest");
            let activate = |cards: Vec<ObjectId>| Action::Activate {
                source: id,
                index: 0,
                choices: Choices {
                    x: cards.len() as u32,
                    cost_picks: vec![cards],
                    ..free()
                },
            };
            assert!(t
                .g
                .check_action(A, &activate(vec![bear, rock, forest, t.own("Island")]))
                .is_err());
            let mut low = t.clone();
            low.run(activate(vec![rock]));
            assert_eq!(low.life(), (40, 40));
            let hand = t.hand(A);
            t.run(activate(vec![rock, forest]));
            assert_eq!(t.life(), (43, 37));
            assert_eq!(t.hand(A), hand + 3);
            moved(&t.g, rock, Graveyard);
            moved(&t.g, forest, Graveyard);
        }
        6 => {
            moved(&t.g, b.foe("Glorious Anthem"), Graveyard);
            b.mode = 1;
            b.cast(n, free());
            assert!(b.kw(bear, Menace));
            b.phase(B, Step::Main1);
            assert!(!b.kw(bear, Menace));
        }
        7 => {
            let mut f = t.clone();
            f.stab(bear);
            assert_eq!(f.life(), (41, 39));
            t.stab(id);
            assert_eq!(t.life(), (41, 39));
        }
        8 => {
            t.next();
            t.attack(&[id]);
            t.post();
            assert_eq!(t.life().1, 35);
            assert_eq!(t.plus(bear), 5);
        }
        9 => {
            let e = t.own(GEAR);
            let act = || Choices::targets(vec![vec![O(e)], vec![O(bear)]]);
            t.activate(id, act());
            assert_eq!(t.g.obj(e).attached_to, Some(bear));
            assert_eq!(t.stats(bear), (6, 2));
            assert!(!t
                .legal(id)
                .iter()
                .any(|a| matches!(a, Action::Activate { .. })));
            t.equip(e, id);
            assert_eq!(t.stats(bear), (2, 2));
            assert_eq!(t.stats(id), (9, 4));
        }
        10 => {
            assert_eq!(t.stats(t.own(ELF)), (2, 2));
            assert_eq!(t.stats(id), (3, 4));
            assert_eq!(t.stats(bear), (2, 2));
            t.next();
            assert_eq!(t.mana(id, 0), 3);
            assert_eq!(t.g.player(A).pool.counts(), [0, 0, 0, 0, 3, 0]);
        }
        11 => {
            assert_eq!(t.life(), (41, 39));
            assert!(!t.g.can_block(id, foe));
            t.stab(id);
            let old = moved(&t.g, id, Graveyard);
            let food = t.own("Gingerbrute");
            t.auto(old);
            moved(&t.g, food, Graveyard);
            t.own(n);
            assert_eq!(t.life(), (42, 38));
        }
        12 => {
            assert_eq!(t.plus(id), 0);
            t.cast(ROCK, free());
            assert_eq!(t.plus(id), 1);
        }
        13 => {
            assert!(t.g.obj(drake).tapped);
            t.phase(B, Step::Main1);
            assert!(!t.g.obj(drake).tapped);
            b.cast("Travel Preparations", one(O(bear)));
            b.aim = O(drake);
            b.cast(n, free());
            b.phase(B, Step::Main1);
            assert!(b.g.obj(drake).tapped);
            b.next();
            b.phase(B, Step::Main1);
            assert!(!b.g.obj(drake).tapped);
        }
        14 => {
            assert_eq!(t.grave(A), 4);
            t.prefer = "Forest";
            t.stab(id);
            t.card("Forest");
            assert_eq!(t.grave(A), 5);
            b.optional = false;
            b.cast(n, free());
            assert_eq!(b.grave(A), 0);
        }
        15 => {
            assert_eq!(t.life(), (43, 40));
            let h = t.hand(A);
            t.cast("Unsummon", one(O(id)));
            assert_eq!(t.hand(A), h + 1);
            assert_eq!(t.deck(A), 15);
            t.card(n);
        }
        16 => {
            t.next();
            let ally = t.own("Civil Servant");
            t.attack(&[id]);
            assert!(t.g.obj(ally).tapped);
            assert_eq!(t.stats(id), (3, 3));
            assert!(t.kw(id, Trample));
            t.phase(B, Step::Main1);
            assert_eq!(t.stats(id), (2, 3));
            assert!(!t.kw(id, Trample));
        }
        17 => {
            t.optional = false;
            assert_eq!(t.stats(id), (0, 3));
            assert!(!t.kw(id, Flying));
            assert!(t.g.seat_markers(A).dungeon.is_some());
            for _ in 0..3 {
                if t.g.dungeons_completed(A) > 0 {
                    break;
                }
                t.cast("Cloister Gargoyle", free());
            }
            assert_eq!(t.g.dungeons_completed(A), 1);
            assert_eq!(t.stats(id), (3, 3));
            assert!(t.kw(id, Flying));
        }
        18 => {
            assert_eq!(t.find(A, ELF, Exile), t.g.player(A).exile[0]);
            t.stab(id);
            let z = moved(&t.g, id, Graveyard);
            let h = t.hand(A);
            t.auto(z);
            moved(&t.g, z, Exile);
            assert_eq!(t.hand(A), h + 1);
        }
        19 => {
            let mut alt = b.clone();
            alt.auto(card);
            let z = moved(&alt.g, card, Exile);
            assert_eq!(alt.tapped(), 2);
            alt.next();
            let a = alt
                .legal(z)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            let k = alt.tapped();
            alt.run(a);
            assert_eq!(alt.tapped() - k, 1);
            t.phase(B, Step::Main1);
            t.me();
            let j = t.card("Behold the Multiverse");
            let k = t.tapped();
            t.auto(j);
            moved(&t.g, j, Exile);
            assert_eq!(t.tapped() - k, 1);
        }
        20 => {
            assert_eq!(t.life(), (42, 40));
            for (mode, target, zone) in [
                (1, b.foe("Glorious Anthem"), Graveyard),
                (2, b.find(A, ROCK, Graveyard), Exile),
            ] {
                let mut f = b.clone();
                f.mode = mode;
                f.aim = O(target);
                f.cast(n, free());
                moved(&f.g, target, zone);
            }
        }
        21 => {
            assert_eq!(t.stats(t.own("Walking Corpse")), (3, 3));
            let mut no = t.clone();
            no.phase(A, Step::End);
            assert!(no.token(A, "Skeleton").is_empty());
            t.stab(bear);
            t.phase(A, Step::End);
            t.check_token("Skeleton", 2, 2);
        }
        22 => {
            assert_eq!(cast_cost, 3);
            t.next();
            let z = t.find(A, BOLT, Graveyard);
            t.aim = O(z);
            t.attack(&[id]);
            moved(&t.g, z, Exile);
            assert_eq!(t.life().1, 35);
        }
        23 => {
            b.attack(&[bear]);
            b.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            b.run(Action::DeclareBlockers { blocks: vec![] });
            b.aim = O(foe);
            b.auto(card);
            moved(&b.g, bear, Hand);
            b.post();
            moved(&b.g, foe, Graveyard);
            assert_eq!(b.life().1, 38);
        }
        24 => {
            assert_eq!(t.stats(id), (1, 1));
            t.cast(SHOCK, one(P(B)));
            assert_eq!(t.deck(A), 15);
            assert_eq!(t.grave(A), 4);
            assert_eq!(t.stats(id), (3, 1));
            assert!(t.kw(id, Flying));
        }
        25 => {
            t.next();
            let h = t.hand(A);
            let z = t.grave(A);
            t.auto(id);
            assert_eq!(t.hand(A), h);
            assert_eq!(t.grave(A), z + 1);
            assert_eq!(t.deck(A), 14);
        }
        26 => {
            t.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
            assert!(t.g.obj(drake).tapped);
            t.next();
            assert!(!t.g.obj(drake).tapped);
        }
        27 => {
            assert_eq!(t.plus(bear), 2);
            t.next();
            t.auto(id);
            assert_eq!(t.plus(bear), 3);
            assert_eq!(t.plus(id), 0);
        }
        29 => {
            assert_eq!(cast_cost, 9);
            t.cast("Murder", one(O(id)));
            let z = moved(&t.g, id, Graveyard);
            let land = t.own("Forest");
            t.activate(
                z,
                Choices {
                    cost_picks: vec![vec![land]],
                    ..free()
                },
            );
            moved(&t.g, land, Graveyard);
            moved(&t.g, z, Hand);
        }
        31 => {
            let old = t.find(A, ELF, Graveyard);
            t.aim = O(old);
            t.stab(id);
            t.card(ELF);
            t.find(A, n, Exile);
        }
        32 => {
            let z = t.check_token("Elf", 1, 1);
            assert!(t.subtype(z, "Warrior"));
        }
        33 => {
            t.check_token("Citizen", 1, 1);
            b.mode = 1;
            b.cast(n, free());
            b.tok("Treasure");
        }
        34 => {
            assert!(t.kw(id, Flying));
            let z = t.check_token("Zombie", 2, 2);
            assert!(!t.g.can_block(z, foe));
        }
        35 => {
            let s = t.own("Carrion Feeder");
            for x in [bear, t.own(ROCK)] {
                t.activate(
                    s,
                    Choices {
                        cost_picks: vec![vec![x]],
                        ..free()
                    },
                );
                assert_eq!(t.life().1, 38);
            }
            assert_eq!(t.plus(s), 2);
        }
        36 => {
            t.next();
            t.attack(&[id]);
            assert_eq!(t.stats(id), (1, 1));
            assert!(t.subtype(id, "Citizen") && !t.g.can_block(drake, id));
            t.auto(id);
            assert!(!t.g.obj(id).tapped);
            assert_eq!(t.stats(id), (0, 4));
            assert!(t.g.can_block(drake, id));
        }
        37 => {
            assert_eq!(t.deck(A), 11);
            assert_eq!(t.hand(A) + t.board(A, ROCK).len(), 1);
        }
        38 => {
            t.auto(id);
            assert_eq!(t.plus(id), 1);
            assert_eq!(t.hand(A), 1);
            t.phase(A, Step::End);
            let z = t.tok("Powerstone");
            assert!(t.g.obj(z).tapped);
        }
        39 => {
            assert_eq!(t.life(), (42, 38));
            assert_eq!(t.scry, 2);
            let land = *b.board(A, "Forest").last().unwrap();
            b.mana(b.own("Island"), 0);
            b.activate(card, one(O(land)));
            let z = moved(&b.g, card, Exile);
            let produces = b.g.legal_mana_actions(A, &|x| x == land);
            assert_eq!(produces.len(), 4);
            let mut colors = vec![];
            for act in produces {
                let mut f = b.clone();
                f.run(act);
                colors.push(f.g.player(A).pool.units()[0].color);
            }
            colors.sort_unstable();
            assert_eq!(colors, [1, 2, 3, 4]);
            let act = b
                .legal(z)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            b.run(act);
            assert_eq!(b.life(), (42, 38));
            b.own(n);
            b.next();
            assert_eq!(b.g.legal_mana_actions(A, &|x| x == land).len(), 1);
        }
        40 => {
            t.next();
            t.auto(id);
            let z = t.tok("Treasure");
            assert_eq!(t.mana(z, 0), 1);
        }
        41 => {
            assert_eq!(t.plus(id), 4);
            assert!(t.kw(id, Trample));
            assert!(!t.kw(bear, Trample));
            b.cast(n, free());
            let z = b.own(n);
            assert!(!b.kw(z, Trample));
            assert_eq!(b.plus(z), 0);
        }
        42 => {
            t.cast("Giant Growth", one(O(id)));
            assert!(t.token(A, "Treasure").is_empty());
            t.attack(&[id]);
            let z = t.tok("Treasure");
            assert_eq!(t.mana(z, 1), 2);
        }
        43 => {
            t.next();
            t.attack(&[id]);
            assert!(!t.g.can_block(drake, id));
            assert!(t.g.can_block(foe, id));
            t.phase(B, Step::Main1);
            assert!(t.g.can_block(drake, id));
        }
        44 => {
            for _ in 0..3 {
                t.cast(ROCK, free());
            }
            assert_eq!(t.energy(), 3);
            let mut low = t.clone();
            low.attack(&[bear]);
            assert_eq!(low.plus(bear), 0);
            t.cast(ROCK, free());
            assert_eq!(t.life().0, 44);
            t.attack(&[bear]);
            assert_eq!(t.energy(), 0);
            assert_eq!(t.plus(bear), 2);
            assert!(t.kw(bear, Flying) && t.subtype(bear, "Angel"));
        }
        45 => {
            let mut block = t.clone();
            block.phase(B, Step::Main1);
            block.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
            block.run(Action::DeclareAttackers {
                attackers: vec![(foe, P(A))],
            });
            block.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            block.run(Action::DeclareBlockers {
                blocks: vec![(id, foe)],
            });
            block.phase(B, Step::Main2);
            moved(&block.g, id, Graveyard);
            assert_eq!(block.deck(A), 16);
            t.stab(id);
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.deck(A), 15);
        }
        46 => {
            assert_eq!(t.plus(id), 2);
            assert!(t.kw(id, Menace) && !t.kw(bear, Menace));
        }
        47 => {
            assert!(t.kw(id, Menace));
            t.card(ELF);
            assert_eq!(t.deck(A), 15);
        }
        48 => {
            let x = t.foe(GEAR);
            t.activate(id, one(O(x)));
            moved(&t.g, x, Exile);
            moved(&t.g, id, Graveyard);
            assert_eq!(t.life().0, 43);
        }
        49 => {
            for _ in 0..2 {
                t.cast("Giant Growth", one(O(id)));
                assert_eq!(t.plus(id), 1);
            }
            assert_eq!(t.stats(id).0, 7);
            t.cast("Murder", one(O(id)));
            assert_eq!(t.life().1, 33);
        }
        50 => {
            for fly in [false, true] {
                let mut f = t.clone();
                f.phase(B, Step::Main1);
                f.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
                let enemy = if fly { drake } else { foe };
                f.run(Action::DeclareAttackers {
                    attackers: vec![(enemy, P(A))],
                });
                f.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
                f.run(Action::DeclareBlockers {
                    blocks: vec![(id, enemy)],
                });
                assert_eq!(f.stats(id).0, if fly { 4 } else { 1 });
            }
        }
        51 => {
            t.stab(id);
            let z = t.check_token("Zombie", 2, 2);
            assert!(!t.g.can_block(z, foe));
        }
        52 => {
            t.mode = 0;
            t.aim = O(foe);
            t.cast(ROCK, free());
            moved(&t.g, foe, Hand);
            let spell = b.put_on_stack(card, free());
            b.play(Action::Pass);
            b.run(Action::cast(
                b.find(B, "Counterspell", Hand),
                vec![O(spell)],
            ));
            moved(&b.g, spell, Graveyard);
        }
        54 => {
            t.cast(
                "Travel Preparations",
                Choices::targets(vec![vec![O(bear), O(id)]]),
            );
            t.phase(A, Step::End);
            assert_eq!(t.token(A, "Insect").len(), 2);
        }
        55 => {
            let act = |i, x| Choices {
                modes: vec![i],
                ..one(O(x))
            };
            t.activate(id, act(0, id));
            assert!(t.kw(id, Trample));
            assert_eq!(t.stats(id), (4, 2));
            assert!(t
                .g
                .check_action(
                    A,
                    &Action::Activate {
                        source: id,
                        index: 0,
                        choices: act(0, id)
                    }
                )
                .is_err());
            t.activate(id, act(1, foe));
            assert!(!t.g.can_block(foe, id));
            assert!(t.g.can_block(foe, bear));
        }
        56 => {
            let z = t.own("Goblin Piker");
            assert_eq!(t.stats(z), (3, 2));
            assert_eq!(t.stats(bear), (2, 2));
            assert!(t
                .g
                .card_view(z)
                .keywords
                .iter()
                .any(|k| matches!(k, Ward(_))));
        }
        57 => {
            let x = t.own(GEAR);
            assert_eq!(t.plus(x), 3);
            assert_eq!(t.stats(x), (3, 3));
            assert!(t.kw(x, Flying) && t.subtype(x, "Homunculus"));
        }
        58 => {
            let mut no = t.clone();
            no.post();
            no.card(BALOTH);
            t.next();
            t.prefer = BALOTH;
            t.attack(&[id]);
            t.post();
            t.own(BALOTH);
        }
        59 => {
            t.next();
            t.aim = O(id);
            t.attack(&[id]);
            assert!(!t.g.can_block(foe, id));
            t.post();
            assert_eq!(t.life(), (41, 38));
            assert_eq!(t.deck(B), 14);
            assert_eq!(t.scry, 1);
        }
        60 => {
            let mut deny = t.clone();
            let raw = deny.put_on_stack(deny.card(SHOCK), one(P(B)));
            deny.play(Action::Pass);
            deny.run(Action::cast(
                deny.find(B, "Counterspell", Hand),
                vec![O(raw)],
            ));
            assert_eq!(deny.life().1, 38);
            let z = t.find(A, BOLT, Graveyard);
            let mut no = t.clone();
            no.phase(B, Step::Main1);
            no.me();
            assert!(!no.legal(z).iter().any(|a| matches!(a, Action::Cast { .. })));
            let act = t
                .legal(z)
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..}if choices.targets==vec![vec![P(B)]]))
                .unwrap();
            t.run(act);
            assert_eq!(t.life().1, 37);
            t.find(A, BOLT, Exile);
        }
        61 => {
            let mut spec = row["fixture"].clone();
            let field = spec["players"][0]["battlefield"].as_array_mut().unwrap();
            field.retain(|l| l == "Forest" || l == "Swamp" || l == BEAR);
            field.extend((0..4).map(|_| serde_json::json!("Forest")));
            let mut low = Table::new(
                mtg_engine::scenario::build(_db, &serde_json::from_value(spec).unwrap()).unwrap(),
            );
            low.cast(n, free());
            let z = low.own(n);
            low.cast("Murder", one(O(z)));
            low.next();
            let k = low.tapped();
            let from = moved(&low.g, z, Graveyard);
            low.auto(from);
            assert_eq!(low.tapped() - k, 5);
            t.cast("Murder", one(O(id)));
            let z = moved(&t.g, id, Graveyard);
            let k = t.tapped();
            let act = t
                .legal(z)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            t.play(act);
            assert_eq!(t.tapped() - k, 1);
            t.settle();
            let x = moved(&t.g, z, Battlefield);
            assert!(t.g.obj(x).tapped);
            t.next();
            t.cast("Murder", one(O(x)));
            moved(&t.g, x, Exile);
        }
        62 => {
            t.next();
            let mut m = t.clone();
            assert_eq!(m.mana(id, 0), 1);
            let x = t.own("Island");
            t.activate(id, one(O(x)));
            assert_eq!(t.stats(x), (4, 4));
            assert!(t.kw(x, Haste) && t.subtype(x, "Elemental"));
            t.phase(B, Step::Main1);
            assert!(!t.g.is_creature(x));
        }
        63 => {
            t.post();
            assert_eq!(t.plus(bear), 0);
            t.phase(A, Step::End);
            assert_eq!(t.plus(bear), 1);
            t.phase(B, Step::End);
            assert_eq!(t.plus(bear), 1);
        }
        _ => panic!("Missing {i}"),
    }
}
