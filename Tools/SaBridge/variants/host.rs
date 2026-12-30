use super::*;
use mtg_engine::{
    card::Keyword,
    decision::Opt,
    CardDb, Choices, Event,
    Target::{Object as O, Player as P},
    Zone::{self, *},
};
const BEAR: &str = "Runeclaw Bear";

const ROCK: &str = "Memnite";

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
    rolls: Vec<i32>,
}
impl Table {
    fn new(g: Game) -> Self {
        Self {
            g,
            aim: P(B),
            prefer: "Island",
            optional: true,
            rolls: vec![],
        }
    }
    #[track_caller]
    fn play(&mut self, a: Action) -> Vec<Event> {
        let who = self.g.pending().player().expect("unexpected end of game");
        let events = self
            .g
            .submit(who, a.clone())
            .unwrap_or_else(|e| panic!("Rejected {a:?} at {:?}: {e:?}", self.g.pending()));
        for e in &events {
            if let Event::DiceRolled {
                player: A,
                sides: 6,
                result,
            } = e
            {
                assert!((1..=6).contains(result));
                self.rolls.push(*result);
            }
        }
        events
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
        self.run(Action::Activate {
            source: src,
            index: 0,
            choices: c,
        })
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
}

// These are in-memory test pieces, never part of a deck or release catalog.
const GRAFT: &str = "Fixture Finch";
const PULSE: &str = "Fixture Crab";
fn fixture(g: &mut Game, label: &str, z: Zone) -> ObjectId {
    let event = if label == GRAFT {
        "SVar:AugmentTrigger:Mode$ SpellCast | ValidCard$ Artifact | ValidActivatingPlayer$ You"
    } else {
        "SVar:AugmentActivated:1"
    };
    let raw=format!("Name:{label}\nManaCost:no cost\nTypes:Creature Bird\nPT:1/2\nColors:blue\nK:Flying\nK:Augment:1 U:+1/+2\n{event}\n");
    let d = mtg_engine::card::CardDef::parse(&raw).unwrap();
    g.create_card(A, std::sync::Arc::new(d), z)
}
fn ability(card: ObjectId, target: ObjectId) -> Action {
    Action::Activate {
        source: card,
        index: 0,
        choices: one(O(target)),
    }
}
fn count(t: &Table, p: PlayerId, z: Zone, n: &str) -> usize {
    let player = t.g.player(p);
    let xs = match z {
        Hand => &player.hand,
        Graveyard => &player.graveyard,
        Library => &player.library,
        _ => panic!(),
    };
    xs.iter().filter(|&&id| t.name(id) == n).count()
}
fn choose(t: &mut Table, i: u64, again: bool) -> Target {
    let target = match i {
        1 | 3 => O(t.foe(if again { "Sol Ring" } else { "Mind Stone" })),
        6 => {
            let n = if again { "Island" } else { "Plains" };
            let land = t
                .board(A, n)
                .into_iter()
                .find(|&x| !t.g.obj(x).tapped)
                .unwrap();
            t.run(Action::ActivateMana {
                source: land,
                index: 0,
                color: None,
            });
            assert!(t.g.obj(land).tapped);
            O(land)
        }
        7 | 14 => O(t.foe("Ancient Brontodon")),
        9 => O(t.find(A, if again { GRAFT } else { "Mer Man" }, Graveyard)),
        15 => O(t.own(BEAR)),
        _ => P(B),
    };
    t.aim = target;
    t.prefer = "Mountain";
    target
}
fn check_effect(t: &Table, prev: &Table, i: u64, id: ObjectId, aim: Target) {
    for x in t.g.players.iter().skip(2) {
        assert_eq!(
            (x.life, x.hand.len(), x.library.len(), x.graveyard.len()),
            (30, 1, 2, 0)
        );
    }
    let target = || if let O(x) = aim { x } else { panic!() };
    let roll = || {
        assert_eq!(t.rolls.len(), prev.rolls.len() + 1);
        *t.rolls.last().unwrap()
    };
    match i {
        0 => assert_eq!(t.life().0 - prev.life().0, roll()),
        1 | 3 => {
            moved(&t.g, target(), Graveyard);
        }
        2 => assert_eq!(prev.life().1 - t.life().1, roll()),
        4 => {
            assert_eq!(
                count(t, A, Graveyard, "Mountain"),
                1 + count(prev, A, Graveyard, "Mountain")
            );
            assert_eq!(prev.deck(A) - t.deck(A), 1);
            assert_eq!(
                count(t, A, Hand, "Forest"),
                1 + count(prev, A, Hand, "Forest")
            );
        }
        5 => assert_eq!(prev.hand(B) - t.hand(B), 1),
        6 => assert!(!t.g.obj(target()).tapped),
        7 => assert_eq!(
            t.g.card_view(target()).damage - prev.g.card_view(target()).damage,
            roll()
        ),
        8 => {
            let gnomes = t.token(A, "Gnome");
            assert_eq!(gnomes.len(), prev.token(A, "Gnome").len() + 1);
            assert!(gnomes.iter().all(|&x| t.stats(x) == (1, 1)
                && t.g
                    .characteristics(x)
                    .types
                    .has(mtg_engine::card::CardType::Artifact)));
        }
        9 => {
            moved(&t.g, target(), Hand);
        }
        10 | 16 => {
            assert_eq!(prev.deck(A), t.deck(A) + 1);
            assert_eq!(
                count(t, A, Hand, "Forest"),
                1 + count(prev, A, Hand, "Forest")
            );
        }
        11 => {
            let old = if prev.g.battlefield.contains(&id) {
                prev.ki(id)
            } else {
                0
            };
            let n = roll();
            assert_eq!(t.ki(id) - old, n);
            let (power, toughness) = if prev.g.battlefield.contains(&id) {
                prev.stats(id)
            } else {
                (1, 1)
            };
            assert_eq!(t.stats(id), (power + n, toughness + n));
        }
        12 => {
            let n = roll() as usize;
            assert_eq!(prev.deck(B) - t.deck(B), n);
            assert_eq!(
                count(t, B, Graveyard, "Island") - count(prev, B, Graveyard, "Island"),
                n
            );
        }
        13 => {
            let (p, q) = prev.stats(prev.own(BEAR));
            assert_eq!(t.stats(t.own(BEAR)), (p + 1, q + 1));
            assert_eq!(t.stats(t.foe("Ancient Brontodon")), (9, 9));
        }
        14 => {
            let (p, q) = prev.stats(target());
            assert_eq!(t.stats(target()), (p - 1, q - 1));
        }
        15 => {
            let (power, toughness) = prev.stats(target());
            assert_eq!(t.ki(target()), 1 + prev.ki(target()));
            assert_eq!(t.stats(target()), (power + 1, toughness + 1));
        }
        _ => panic!("unknown host {i}"),
    }
}
fn scenario(mut g: Game, row: &Value) {
    let n = row["name"].as_str().unwrap();
    let i = row["host"].as_u64().unwrap();
    let one_card = fixture(&mut g, GRAFT, Hand);
    let next_card = fixture(&mut g, PULSE, Hand);
    if i == 9 {
        fixture(&mut g, GRAFT, Graveyard);
    }
    let mut t = Table::new(g);
    let src = t.card(n);
    let normal = t.own(BEAR);
    assert!(!t.legal(src).is_empty());
    assert!(t.legal(one_card).is_empty());
    assert!(t
        .g
        .clone()
        .submit(A, Action::cast(one_card, vec![]))
        .is_err());
    assert!(t.g.clone().submit(A, ability(one_card, normal)).is_err());
    let aim = choose(&mut t, i, false);
    let pre = t.clone();
    if matches!(i, 1 | 3 | 4 | 6 | 10) {
        let mut declined = t.clone();
        declined.optional = false;
        declined.cast(n, free());
        assert_eq!(declined.deck(A), pre.deck(A));
        assert_eq!(declined.hand(A), pre.hand(A) - 1);
        if let O(x) = aim {
            assert_eq!(declined.g.obj(x).zone, Battlefield);
            assert_eq!(declined.g.obj(x).tapped, pre.g.obj(x).tapped);
        }
    }
    let stack = t.put_on_stack(src, free());
    t.settle();
    let h = moved(&t.g, stack, Battlefield);
    assert!(t.g.characteristics(h).types.has_subtype("Host"));
    assert_eq!(t.name(h), n);
    assert!(t.g.merged_cards(h).is_empty());
    check_effect(&t, &pre, i, h, aim);
    let (p, q) = t.stats(h);
    for (aug, label) in [(one_card, GRAFT), (next_card, PULSE)] {
        let mut s = t.clone();
        assert!(s
            .legal(aug)
            .iter()
            .any(|a| matches!(a,Action::Activate{choices,..}if choices.targets==vec![vec![O(h)]])));
        let mut fizzled = s.clone();
        fizzled.play(ability(aug, h));
        fizzled.run(Action::cast(fizzled.card("Boomerang"), vec![O(h)]));
        assert_eq!(fizzled.g.obj(aug).zone, Hand);
        moved(&fizzled.g, h, Hand);
        s.run(ability(aug, h));
        let parts = s.g.merged_cards(h);
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].def.name, n);
        assert_eq!(parts[1].def.name, label);
        assert_eq!(s.g.obj(aug).zone, Gone);
        assert!(s.kw(h, Keyword::Flying));
        assert_eq!(s.stats(h), (p + 1, q + 2));
        assert!(s.g.characteristics(h).types.has_subtype("Bird"));
        assert_eq!(s.g.mana_value_of(h), t.g.mana_value_of(h));
        assert_eq!(s.g.card_view(h).name, format!("{label} {n}"));
        assert!(s
            .g
            .characteristics(h)
            .colors
            .contains(&mtg_engine::mana::Color::U));
        let other = if aug == one_card { next_card } else { one_card };
        assert!(!s.g.characteristics(h).types.has_subtype("Host"));
        assert!(
            s.g.clone().submit(A, ability(other, h)).is_err(),
            "repeated augment"
        );
        assert!(s.legal(other).is_empty());
        let aim = choose(&mut s, i, true);
        let before = s.clone();
        if aug == one_card {
            s.cast(ROCK, free());
        } else {
            let c = if matches!(i, 1 | 2 | 3 | 5 | 6 | 7 | 9 | 12 | 14 | 15) {
                one(aim)
            } else {
                free()
            };
            s.activate(h, c);
        }
        check_effect(&s, &before, i, h, aim);
        if matches!(i, 13 | 14) {
            let mut expiry = s.clone();
            expiry.until(|g| quiet(g) && g.active == B && g.step == mtg_engine::Step::Main1);
            assert_eq!(expiry.stats(expiry.own(BEAR)), (2, 2));
            assert_eq!(expiry.stats(expiry.foe("Ancient Brontodon")), (9, 9));
        }
        for (spell, dst) in [("Murder", Graveyard), ("Boomerang", Hand)] {
            let mut out = s.clone();
            out.cast(spell, one(O(h)));
            for part in [n, label] {
                assert_eq!(count(&out, A, dst, part), 1 + count(&s, A, dst, part));
            }
            let card = out.find(A, n, dst);
            assert_eq!(out.g.obj(card).card.name, n);
            assert!(out.g.merged_cards(card).is_empty());
            assert_eq!(out.g.obj(h).zone, Gone);
        }
    }
}
pub(super) fn check(g: Game, row: &Value, db: &mut CardDb) {
    scenario(g, row);
    let mut spec = row["fixture"].clone();
    for _ in 0..2 {
        spec["players"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"life":30,"hand":["Island"],"library":["Forest","Forest"]}));
    }
    let four = mtg_engine::scenario::build(db, &serde_json::from_value(spec).unwrap()).unwrap();
    scenario(four, row);
}
