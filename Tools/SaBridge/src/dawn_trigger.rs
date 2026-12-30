//! Real actions for the trigger lane. Fixture additions precede all play.
//! Keep the returned events to correlate random results, zone changes and effects.
use super::*;
use mtg_engine::{decision::Opt, mana::Color, scenario, Event, Zone};

struct Trial {
    g: Game,
    events: Vec<Event>,
    aim: Target,
    prefer: &'static str,
    max_targets: bool,
}

fn ready(g: &Game) -> bool {
    matches!(g.pending(), Decision::Priority { .. })
        && g.stack.is_empty()
        && g.cast_window().is_none()
}

impl Trial {
    fn submit(&mut self, a: Action) {
        let p = self.g.pending().player().unwrap();
        let events = self
            .g
            .submit(p, a.clone())
            .unwrap_or_else(|e| panic!("{p:?} {a:?}: {e:?}"));
        self.events.extend(events);
    }

    fn until(&mut self, done: impl Fn(&Game) -> bool) {
        for _ in 0..240 {
            if done(&self.g) {
                return;
            }
            let a = match self.g.pending() {
                Decision::Priority { .. } if self.g.cast_window().is_some() => {
                    let id = self.g.cast_window().unwrap().card;
                    self.legal(id,|a|matches!(a,Action::Cast{choices,..}if choices.targets.is_empty()||choices.targets.iter().flatten().any(|x|*x==self.aim)))
                }
                Decision::PickTargets {
                    mut options,
                    min,
                    max,
                    ..
                } => {
                    options.sort_by_key(|t| *t != self.aim);
                    options.truncate(if self.max_targets {
                        max
                    } else {
                        min.max(1).min(max)
                    });
                    Action::PickTargets { targets: options }
                }
                Decision::PickCards {
                    mut options, max, ..
                } => {
                    options.sort_by_key(|&id| self.g.obj(id).card.name != self.prefer);
                    options.truncate(max);
                    Action::PickCards { cards: options }
                }
                Decision::PickOptions { options, .. }
                    if options
                        .iter()
                        .any(|o| matches!(o, Opt::Subtype(_) | Opt::Color(_))) =>
                {
                    let pick = options
                        .iter()
                        .position(|o| match o {
                            Opt::Subtype(s) => s == self.prefer,
                            Opt::Color(c) => *c == Color::R,
                            _ => false,
                        })
                        .expect("requested subtype or mana color");
                    Action::PickOptions { picks: vec![pick] }
                }
                _ => scenario::default_answer(&self.g).unwrap().1,
            };
            self.submit(a);
        }
        panic!("did not reach expected state: {:?}", self.g.pending())
    }
    fn phase(&mut self, p: PlayerId, s: Step) {
        self.until(|g| g.active == p && g.step == s && ready(g))
    }
    fn next(&mut self) {
        self.phase(B, Step::Main1);
        self.phase(A, Step::Main1)
    }
    fn run(&mut self, a: Action) {
        self.submit(a);
        self.until(ready)
    }
    fn cast(&mut self, c: ObjectId) {
        self.run(Action::cast(c, vec![]))
    }
    fn cast_x(&mut self, c: ObjectId, x: u32) {
        let mut a = Action::cast(c, vec![]);
        if let Action::Cast { choices, .. } = &mut a {
            choices.x = x;
        }
        self.run(a)
    }
    fn legal(&self, id: ObjectId, ok: impl Fn(&Action) -> bool) -> Action {
        let p = self.g.pending().player().unwrap();
        let actions = self.g.legal_actions_of_card(p, id);
        actions
            .iter()
            .find(|a| ok(a))
            .unwrap_or_else(|| {
                panic!(
                    "no expected action on {}: {actions:?}",
                    self.g.obj(id).card.name
                )
            })
            .clone()
    }
    fn mana(&mut self, id: ObjectId) {
        let a = self
            .g
            .legal_mana_actions(A, &|x| x == id)
            .into_iter()
            .next()
            .expect("mana activation");
        self.run(a)
    }
    fn attack(&mut self, id: ObjectId) {
        self.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
        self.run(Action::DeclareAttackers {
            attackers: vec![(id, Target::Player(B))],
        });
    }
    fn field(&self, p: PlayerId, name: &str) -> ObjectId {
        *self
            .g
            .battlefield
            .iter()
            .find(|&&id| self.g.obj(id).controller == p && self.g.obj(id).card.name == name)
            .unwrap_or_else(|| panic!("missing {name}"))
    }
    fn check_pt(&self, id: ObjectId, p: i32, t: i32) {
        assert!(self.g.battlefield.contains(&id));
        let v = self.g.card_view(id);
        assert_eq!((v.power, v.toughness), (Some(p), Some(t)), "{}", v.name)
    }
    fn kw(&self, id: ObjectId, k: &str) -> bool {
        self.g
            .card_view(id)
            .keywords
            .iter()
            .any(|x| format!("{x:?}") == k)
    }
    fn count(&self, z: &[ObjectId], n: &str) -> usize {
        z.iter()
            .filter(|&&id| self.g.obj(id).card.name == n)
            .count()
    }
    fn tokens(&self, kind: &str, n: usize) -> Vec<ObjectId> {
        let ids: Vec<_> = self
            .g
            .battlefield
            .iter()
            .copied()
            .filter(|&id| {
                self.g.obj(id).token
                    && self.g.obj(id).controller == A
                    && self.g.characteristics(id).types.has_subtype(kind)
            })
            .collect();
        assert_eq!(ids.len(), n, "{kind} tokens");
        ids
    }
    fn life(&self, a: i32, b: i32) {
        assert_eq!((self.g.player(A).life, self.g.player(B).life), (a, b))
    }
    fn roll(&self, s: i32) -> i32 {
        let results: Vec<_> = self
            .events
            .iter()
            .filter_map(|e| {
                if let Event::DiceRolled {
                    player: A,
                    sides,
                    result,
                } = e
                {
                    assert_eq!(*sides, s);
                    Some(*result)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(results.len(), 1);
        assert!((1..=s).contains(&results[0]));
        results[0]
    }
}

pub(super) fn check(g: Game, r: &Value, db: &mut mtg_engine::CardDb) {
    let mut t = Trial {
        g,
        events: vec![],
        aim: Target::Player(B),
        prefer: "",
        max_targets: false,
    };
    let n = r["name"].as_str().unwrap();
    let c = t.g.player(A).hand[0];
    assert_eq!(t.g.obj(c).card.name, n);
    let bear = t.field(A, "Runeclaw Bear");
    let bot = t.field(A, "Memnite");
    let enemy = t.field(B, "Memnite");
    let drake = t.field(B, "Wind Drake");
    let baloth = t.field(B, "Rumbling Baloth");
    let lib = t.g.player(A).library.clone();
    let mut add = |t: &mut Trial, p: PlayerId, z: Zone, name: &str| {
        assert!(t.events.is_empty());
        let id = t.g.create_card(p, db.get(name).unwrap(), z);
        t.g.refresh();
        id
    };
    match n {
        "Dying Wish" | "Murder Investigation" | "Spirit Loop" | "Flamespeaker's Will" => {
            let shock = add(&mut t, A, Zone::Hand, "Shock");
            t.run(Action::cast(c, vec![Target::Object(bear)]));
            let aura = t.field(A, n);
            assert_eq!(t.g.obj(aura).attached_to, Some(bear));
            if n == "Flamespeaker's Will" {
                t.check_pt(bear, 3, 3);
                t.aim = Target::Object(enemy);
                t.attack(bear);
                t.phase(A, Step::Main2);
                t.life(40, 37);
                assert_eq!(t.count(&t.g.player(B).graveyard, "Memnite"), 1);
                assert!(t.g.battlefield.contains(&bot));
            } else {
                if n == "Spirit Loop" {
                    t.attack(bear);
                    t.phase(A, Step::Main2);
                    t.life(42, 38)
                }
                t.run(Action::cast(shock, vec![Target::Object(bear)]));
                assert_eq!(t.count(&t.g.player(A).graveyard, "Runeclaw Bear"), 1);
                match n {
                    "Dying Wish" => t.life(42, 38),
                    "Murder Investigation" => {
                        for id in t.tokens("Soldier", 2) {
                            t.check_pt(id, 1, 1)
                        }
                    }
                    "Spirit Loop" => assert_eq!(t.count(&t.g.player(A).hand, n), 1),
                    _ => unreachable!(),
                }
            }
            assert_eq!(
                t.count(&t.g.player(A).graveyard, n),
                usize::from(n != "Spirit Loop")
            );
        }
        "Ethereal Investigator" | "Master's Councillors" => {
            let draw = add(&mut t, A, Zone::Hand, "Divination");
            if n == "Master's Councillors" {
                for _ in 0..3 {
                    add(&mut t, B, Zone::Graveyard, "Forest");
                }
            }
            t.cast(c);
            let source = t.field(A, n);
            if n == "Ethereal Investigator" {
                t.tokens("Clue", 1);
                t.tokens("Spirit", 0);
            } else {
                t.check_pt(source, 1, 3);
            }
            t.cast(draw);
            assert_eq!(t.g.player(A).hand.len(), 2);
            if n == "Ethereal Investigator" {
                let s = t.tokens("Spirit", 1)[0];
                t.check_pt(s, 1, 1);
                assert!(t.kw(s, "Flying"));
            } else {
                assert_eq!(t.g.player(B).graveyard.len(), 7);
                t.check_pt(source, 3, 3);
            }
        }
        "Extraordinary Journey" => {
            t.max_targets = true;
            t.aim = Target::Object(bear);
            t.cast_x(c, 2);
            assert_eq!(t.g.player(A).exile.len(), 2);
            let ex = t.g.player(A).exile.clone();
            for id in ex {
                let a = t.legal(id, |a| matches!(a, Action::Cast { .. }));
                t.run(a);
                assert_eq!(t.g.player(A).hand.len(), 1);
            }
            assert!(t.g.player(A).exile.is_empty());
            t.field(A, "Runeclaw Bear");
            t.field(A, "Memnite");
        }
        "Goldvein Hydra" | "Lifeblood Hydra" | "Termagant Swarm" | "Tervigon"
        | "Hungering Hydra" => {
            let shock = add(&mut t, A, Zone::Hand, "Shock");
            let x = match n {
                "Tervigon" | "Termagant Swarm" => 5,
                "Hungering Hydra" => 3,
                _ => 2,
            };
            let kill = if n == "Termagant Swarm" {
                add(&mut t, A, Zone::Battlefield, "Swamp");
                add(&mut t, A, Zone::Hand, "Murder")
            } else {
                shock
            };
            t.cast_x(c, x);
            let hydra = t.field(A, n);
            t.check_pt(hydra, x as i32, x as i32);
            if x == 5 {
                assert_eq!(t.count(&t.g.player(A).hand, "Forest"), 1);
            }
            if n == "Tervigon" {
                t.next();
                t.attack(hydra);
                t.phase(A, Step::Main2);
                t.life(40, 35);
            } else {
                t.run(Action::cast(kill, vec![Target::Object(hydra)]));
                if n != "Hungering Hydra" {
                    assert_eq!(t.count(&t.g.player(A).graveyard, n), 1);
                }
            }
            match n {
                "Goldvein Hydra" => {
                    for id in t.tokens("Treasure", 2) {
                        assert!(t.g.obj(id).tapped)
                    }
                }
                "Lifeblood Hydra" => {
                    t.life(42, 40);
                    assert_eq!(t.g.player(A).hand.len(), 2);
                }
                "Hungering Hydra" => {
                    t.check_pt(hydra, 5, 5);
                    assert_eq!(t.g.obj(hydra).damage, 2);
                }
                _ => {
                    for id in t.tokens("Tyranid", 5) {
                        t.check_pt(id, 1, 1)
                    }
                }
            }
        }
        "Ingenious Prodigy" => {
            t.cast_x(c, 2);
            let id = t.field(A, n);
            t.check_pt(id, 2, 3);
            for i in 1..=3 {
                t.phase(B, Step::Main1);
                t.phase(A, Step::Upkeep);
                let left = (2 - i).max(0);
                t.check_pt(id, left, left + 1);
                assert_eq!(t.g.player(A).hand.len(), (i - 1 + i.min(2)) as usize);
            }
        }
        "Hugs, Grisly Guardian" => {
            let land = add(&mut t, A, Zone::Hand, "Island");
            t.cast_x(c, 3);
            assert_eq!(t.g.player(A).exile.len(), 3);
            let ex = t.g.player(A).exile.clone();
            for card in [land, ex[0]] {
                t.run(Action::PlayLand { card, back: false });
            }
            t.next();
            let a = t.legal(ex[1], |a| matches!(a, Action::Cast { .. }));
            t.run(a);
            t.field(A, "Wind Drake");
            t.legal(ex[2], |a| matches!(a, Action::Cast { .. }));
            t.next();
            assert_eq!(t.g.player(A).exile, vec![ex[2]]);
            assert!(t.g.legal_actions_of_card(A, ex[2]).is_empty());
        }
        "Mutagen Man, Living Ooze" | "Springleaf Parade" => {
            t.cast_x(c, 2);
            if n == "Springleaf Parade" {
                let tokens = t.tokens("Shapeshifter", 2);
                for &id in &tokens {
                    t.check_pt(id, 1, 1);
                    assert!(t.kw(id, "Changeling"));
                }
                t.next();
                t.mana(tokens[0]);
                assert_eq!(t.g.player(A).pool.total(), 1);
            } else {
                let id = t.tokens("Mutagen", 2)[0];
                let a=t.legal(id,|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().any(|t|*t==Target::Object(bear))));
                let tapped =
                    |g: &Game| g.battlefield.iter().filter(|&&id| g.obj(id).tapped).count();
                let before = tapped(&t.g);
                t.run(a);
                assert_eq!(tapped(&t.g), before);
                t.tokens("Mutagen", 1);
                t.check_pt(bear, 3, 3);
            }
        }
        "Old Stickfingers" => {
            t.cast_x(c, 2);
            t.check_pt(t.field(A, n), 3, 3);
            let grave = &t.g.player(A).graveyard;
            for creature in ["Wind Drake", "Memnite"] {
                assert_eq!(t.count(grave, creature), 1);
            }
            let after = &t.g.player(A).library;
            assert_eq!(&after[2..], &lib[..lib.len() - 4]);
            assert_eq!(t.count(&after[..2], "Forest"), 1);
            assert_eq!(t.count(&after[..2], "Shock"), 1);
        }
        "Utopia Sprawl" => {
            let id = t.field(A, "Forest");
            let spare = add(&mut t, A, Zone::Battlefield, "Forest");
            t.mana(spare);
            t.run(Action::cast(c, vec![Target::Object(id)]));
            assert_eq!(t.g.obj(t.field(A, n)).attached_to, Some(id));
            t.mana(id);
            assert_eq!(t.g.player(A).pool.counts(), [0, 0, 0, 1, 1, 0]);
        }
        "Amarant Coral"
        | "Grenzo's Ruffians"
        | "Ancient Silver Dragon"
        | "Kotis, the Fangkeeper" => {
            if n == "Kotis, the Fangkeeper" {
                add(&mut t, B, Zone::Library, "Wind Drake");
                add(&mut t, B, Zone::Library, "Runeclaw Bear");
                add(&mut t, B, Zone::Library, "Forest");
            }
            t.cast(c);
            t.next();
            let source = t.field(A, n);
            if n == "Amarant Coral" {
                assert!(t.g.must_attack(source));
            }
            let start = t.events.len();
            let hand = t.g.player(A).hand.len();
            t.attack(source);
            if n == "Grenzo's Ruffians" {
                t.check_pt(source, 3, 3);
            }
            t.phase(A, Step::Main2);
            let damage = match n {
                "Amarant Coral" => 5,
                "Grenzo's Ruffians" => 3,
                "Ancient Silver Dragon" => 8,
                _ => 2,
            };
            t.life(40, 40 - damage);
            assert!(t.events[start..]
                .iter()
                .any(|e| matches!(e,Event::TriggerPut{source:id,..}if *id==source)));
            if n == "Ancient Silver Dragon" {
                assert_eq!(t.g.player(A).hand.len(), hand + t.roll(20) as usize);
                assert_eq!(t.g.hand_size_limit(A), None);
                t.phase(B, Step::Upkeep);
                assert_eq!(t.g.hand_size_limit(A), None);
            }
            if n == "Kotis, the Fangkeeper" {
                assert_eq!(t.g.player(B).library.len(), 25);
                assert_eq!(t.count(&t.g.player(B).exile, "Wind Drake"), 1);
                let stolen =
                    t.g.battlefield
                        .iter()
                        .copied()
                        .find(|&id| t.g.obj(id).owner == B && t.g.obj(id).controller == A)
                        .unwrap();
                assert_eq!(t.g.obj(stolen).card.name, "Runeclaw Bear");
            }
        }
        "Bothersome Quasit" => {
            let shock = add(&mut t, A, Zone::Hand, "Shock");
            t.cast(c);
            t.aim = Target::Object(drake);
            t.run(Action::cast(shock, vec![Target::Player(B)]));
            assert!(t.g.must_attack(drake) && !t.g.must_attack(baloth));
            t.attack(bear);
            assert!(t.g.cant_block(drake) || !t.g.can_block(drake, bear));
            t.next();
            assert!(!t.g.must_attack(drake));
        }
        "Cait Sith, Fortune Teller" => {
            add(&mut t, A, Zone::Library, "Wind Drake");
            t.cast(c);
            t.aim = Target::Object(bear);
            t.phase(A, Step::BeginCombat);
            t.check_pt(bear, 5, 2);
            t.phase(A, Step::Main2);
            let ex = t.g.player(A).exile[0];
            assert_eq!(t.g.obj(ex).card.name, "Wind Drake");
            let a = t.legal(ex, |a| matches!(a, Action::Cast { .. }));
            t.run(a);
            t.field(A, "Wind Drake");
            t.phase(B, Step::Upkeep);
            t.check_pt(bear, 2, 2);
        }
        "Crabomination" => {
            t.prefer = "Runeclaw Bear";
            let a = t.legal(
                c,
                |a| matches!(a,Action::Cast{choices,..}if choices.sacrifice.contains(&bot)),
            );
            t.run(a);
            t.field(A, n);
            assert_eq!(t.count(&t.g.player(A).graveyard, "Memnite"), 1);
            assert_eq!(t.g.player(B).hand.len(), 1);
            assert_eq!(t.g.player(B).library.len(), 24);
            assert_eq!(t.g.player(B).graveyard.len(), 0);
            assert_eq!(t.g.player(B).exile.len(), 2);
            assert!(t.g.battlefield.iter().any(|&id| t.g.obj(id).owner == B
                && t.g.obj(id).controller == A
                && t.g.obj(id).card.name == "Runeclaw Bear"));
        }
        "Cream of the Crop" => {
            let x = add(&mut t, A, Zone::Hand, "Runeclaw Bear");
            t.cast(c);
            t.prefer = "Wind Drake";
            t.cast(x);
            let after = &t.g.player(A).library;
            assert_eq!(after.len(), lib.len());
            assert_eq!(t.g.obj(*after.last().unwrap()).card.name, "Wind Drake");
            assert_eq!(t.g.obj(after[0]).card.name, "Forest");
            assert_eq!(&after[1..after.len() - 1], &lib[..lib.len() - 2]);
        }
        "Doomgape" => {
            t.cast(c);
            t.prefer = "Runeclaw Bear";
            t.next();
            t.life(42, 40);
            assert_eq!(t.count(&t.g.player(A).graveyard, "Runeclaw Bear"), 1);
            t.field(A, n);
        }
        "Dragon's Eye Savants" => {
            add(&mut t, A, Zone::Hand, "Wind Drake");
            let a = t.legal(
                c,
                |a| matches!(a,Action::Cast{choices,..}if choices.face_down),
            );
            t.run(a);
            let source =
                *t.g.battlefield
                    .iter()
                    .find(|&&id| t.g.is_face_down(id))
                    .unwrap();
            t.check_pt(source, 2, 2);
            let flip = t.legal(source, |a| matches!(a, Action::Activate { .. }));
            t.run(flip);
            t.check_pt(source, 0, 6);
            assert!(!t.g.is_face_down(source));
            assert!(t.events.iter().any(|e|matches!(e,Event::LookedAtHand{player:B,viewer:A,cards}if cards==&t.g.player(B).hand)));
        }
        "Elvish Soultiller" => {
            add(&mut t, A, Zone::Graveyard, "Llanowar Elves");
            add(&mut t, A, Zone::Battlefield, "Swamp");
            let kill = add(&mut t, A, Zone::Hand, "Murder");
            t.prefer = "Elf";
            t.cast(c);
            t.run(Action::cast(kill, vec![Target::Object(t.field(A, n))]));
            assert!(t.events.contains(&Event::Shuffled { player: A }));
            for name in [n, "Llanowar Elves"] {
                assert_eq!(t.count(&t.g.player(A).library, name), 1);
            }
            assert_eq!(t.count(&t.g.player(A).graveyard, "Walking Corpse"), 1);
        }
        "Flaming Tyrannosaurus" | "Keeper of Secrets" => {
            let flash = add(&mut t, A, Zone::Graveyard, "Think Twice");
            let shock = add(&mut t, A, Zone::Hand, "Shock");
            add(&mut t, A, Zone::Battlefield, "Swamp");
            let kill = add(&mut t, A, Zone::Hand, "Murder");
            t.cast(c);
            let id = t.field(A, n);
            t.run(Action::cast(shock, vec![Target::Player(B)]));
            t.life(40, 38);
            t.next();
            let a = t.legal(flash, |a| matches!(a, Action::Cast { .. }));
            t.run(a);
            assert_eq!(t.count(&t.g.player(A).exile, "Think Twice"), 1);
            if n == "Flaming Tyrannosaurus" {
                t.life(40, 35);
                t.check_pt(id, 6, 6);
                t.run(Action::cast(kill, vec![Target::Object(id)]));
                t.life(40, 29);
            } else {
                t.life(40, 36);
            }
        }
        "Form of the Stax Player" => {
            let pool = t.g.card_library.clone().unwrap_or_else(|| {
                std::sync::Arc::new(mtg_engine::db::CardLibrary::new(mtgb_sa::catalog_db(&[])))
            });
            let names = [
                "Aven Mindcensor",
                "Drannith Magistrate",
                "Ghostly Prison",
                "Hushbringer",
                "Smokestack",
                "Thalia, Guardian of Thraben",
            ];
            let mut seen = std::collections::BTreeSet::new();
            let mut fixture: scenario::Scenario =
                serde_json::from_value(r["fixture"].clone()).unwrap();
            fixture.players[0].hand.push("Naturalize".into());
            // Inspect each outcome of the pinned random pool and the linked sacrifice.
            for seed in [0, 1, 2, 3, 5, 19] {
                fixture.seed = seed;
                t.g = scenario::build(db, &fixture).unwrap();
                t.g.set_card_library(pool.clone());
                t.events.clear();
                let hand = t.g.player(A).hand.clone();
                t.cast(hand[0]);
                t.next();
                let tokens: Vec<_> =
                    t.g.battlefield
                        .iter()
                        .copied()
                        .filter(|&id| t.g.obj(id).token || t.g.obj(id).token_card)
                        .collect();
                assert_eq!(tokens.len(), 1);
                let token = tokens[0];
                let made = &t.g.obj(token).card.name;
                assert!(names.contains(&made.as_str()));
                assert!(
                    seen.insert(made.clone()),
                    "duplicate random result for seed {seed}"
                );
                assert_eq!(t.g.obj(token).controller, A);
                t.run(Action::cast(hand[1], vec![Target::Object(t.field(A, n))]));
                assert!(!t.g.battlefield.contains(&token));
                assert!(t.events.contains(&Event::Sacrificed {
                    card: token,
                    player: A
                }));
            }
            assert_eq!(seen.len(), names.len());
        }
        "Fíli the Pathfinder" => {
            let x = add(&mut t, A, Zone::Hand, "Dwarven Trader");
            let artifact = add(&mut t, A, Zone::Hand, "Ornithopter");
            t.cast(c);
            t.check_pt(t.tokens("Dwarf", 1)[0], 2, 2);
            t.check_pt(bear, 2, 2);
            t.cast(x);
            t.tokens("Dwarf", 2);
            t.cast(artifact);
            t.check_pt(bear, 3, 3);
            t.check_pt(drake, 2, 2);
            for id in t.tokens("Dwarf", 2) {
                t.check_pt(id, 3, 3);
            }
        }
        "Grishnákh, Brash Instigator" => {
            t.aim = Target::Object(drake);
            t.cast(c);
            let orc = t.tokens("Army", 1)[0];
            t.check_pt(orc, 2, 2);
            assert!(t.g.characteristics(orc).types.has_subtype("Orc"));
            assert_eq!(t.g.obj(drake).controller, A);
            assert!(t.kw(drake, "Haste"));
            t.attack(drake);
            t.phase(B, Step::Main1);
            assert_eq!(t.g.obj(drake).controller, B);
            assert!(!t.kw(drake, "Haste"));
        }
        "Inga and Esika" => {
            let x = add(&mut t, A, Zone::Hand, "Gray Ogre");
            t.cast(c);
            let id = t.field(A, n);
            t.next();
            for i in [bear, bot, id] {
                assert!(t.kw(i, "Vigilance"));
                let a =
                    t.g.legal_mana_actions(A, &|o| o == i)
                        .into_iter()
                        .find(|a| {
                            matches!(
                                a,
                                Action::ActivateMana {
                                    color: Some(Color::R),
                                    ..
                                }
                            )
                        })
                        .unwrap();
                t.run(a);
            }
            assert_eq!(t.g.restricted_mana(A), 3);
            let before = t.g.player(A).hand.len();
            t.cast(x);
            t.field(A, "Gray Ogre");
            assert_eq!(t.g.player(A).hand.len(), before);
            assert_eq!(t.g.player(A).pool.total(), 0);
        }
        "Inhumaniac" | "Swarming Goblins" => {
            t.cast(c);
            if n == "Inhumaniac" {
                t.next();
                let v = match t.roll(6) {
                    1 | 2 => 1,
                    3 | 4 => 2,
                    _ => 3,
                };
                t.check_pt(t.field(A, n), v, v);
            } else {
                let v = match t.roll(20) {
                    1..=9 => 1,
                    10..=19 => 2,
                    _ => 3,
                };
                for id in t.tokens("Goblin", v) {
                    t.check_pt(id, 1, 1);
                }
            }
        }
        "Loyal Unicorn" => {
            let commander =
                t.g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
            t.g.refresh();
            t.cast(commander);
            t.cast(c);
            assert!(!t.kw(bear, "Vigilance"));
            t.attack(bear);
            assert!(!t.g.obj(bear).tapped);
            assert!(t.kw(bear, "Vigilance"));
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            t.run(Action::DeclareBlockers {
                blocks: vec![(baloth, bear)],
            });
            t.phase(A, Step::Main2);
            t.check_pt(bear, 2, 2);
            assert_eq!(t.g.obj(bear).damage, 0);
            assert_eq!(t.g.obj(baloth).damage, 2);
            t.phase(B, Step::Upkeep);
            assert!(!t.kw(bear, "Vigilance"));
        }
        "Militant Angel" => {
            t.attack(bear);
            t.phase(A, Step::Main2);
            t.cast(c);
            let id = t.tokens("Knight", 1)[0];
            t.check_pt(id, 2, 2);
            assert!(t.kw(id, "Vigilance"));
        }
        "Mount Velus Manticore" => {
            add(&mut t, A, Zone::Hand, "Memnite");
            t.cast(c);
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.count(&t.g.player(A).graveyard, "Memnite"), 1);
            t.life(40, 38);
        }
        "Nadaar, Selfless Paladin" => {
            t.cast(c);
            let id = t.field(A, n);
            let mut last = t.g.seat_markers(A).dungeon.unwrap();
            for _ in 0..7 {
                t.next();
                t.attack(id);
                if t.g.dungeons_completed(A) == 1 {
                    break;
                }
                let current = t.g.seat_markers(A).dungeon.unwrap();
                assert_eq!(current.0, last.0);
                assert_ne!(last.1, current.1);
                last = current;
            }
            assert_eq!(t.g.dungeons_completed(A), 1);
            t.check_pt(bot, 2, 2);
        }
        "Nimble Obstructionist" => {
            let shooter = add(&mut t, B, Zone::Battlefield, "Prodigal Sorcerer");
            t.phase(B, Step::Main1);
            let a=t.legal(shooter,|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().any(|x|*x==Target::Player(A))));
            t.submit(a);
            t.until(|g| matches!(g.pending(), Decision::Priority { player: A }));
            assert_eq!(t.g.stack.len(), 1);
            let cycle = t.legal(c, |a| matches!(a, Action::Activate { .. }));
            t.run(cycle);
            t.life(40, 40);
            assert_eq!(t.count(&t.g.player(A).graveyard, n), 1);
            assert_eq!(t.count(&t.g.player(A).hand, "Forest"), 1);
            assert!(t.g.obj(shooter).tapped);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::TriggerPut { player: A, .. })));
        }
        "Ogre Battlecaster" => {
            add(&mut t, A, Zone::Battlefield, "Mountain");
            t.cast(c);
            t.next();
            let id = t.field(A, n);
            t.attack(id);
            assert_eq!(t.count(&t.g.player(A).exile, "Shock"), 1);
            t.life(40, 38);
            t.check_pt(id, 4, 3);
            assert_eq!(
                t.g.battlefield
                    .iter()
                    .filter(|&&i| t.g.obj(i).tapped && t.g.obj(i).card.name == "Mountain")
                    .count(),
                3
            );
            t.phase(B, Step::Main1);
            t.check_pt(id, 3, 3);
        }
        "Retched Wretch" => {
            let scar = add(&mut t, A, Zone::Hand, "Scar");
            let second = add(&mut t, A, Zone::Hand, "Scar");
            let shock = add(&mut t, A, Zone::Hand, "Shock");
            add(&mut t, A, Zone::Battlefield, "Mountain");
            add(&mut t, A, Zone::Battlefield, "Mountain");
            t.cast(c);
            let id = t.field(A, n);
            t.run(Action::cast(scar, vec![Target::Object(id)]));
            t.check_pt(id, 3, 1);
            t.run(Action::cast(shock, vec![Target::Object(id)]));
            let returned = t.field(A, n);
            assert_ne!(returned, id);
            t.check_pt(returned, 4, 2);
            t.run(Action::cast(second, vec![Target::Object(returned)]));
            t.check_pt(returned, 3, 1);
            t.next();
            t.attack(returned);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            t.run(Action::DeclareBlockers {
                blocks: vec![(baloth, returned)],
            });
            t.phase(A, Step::Main2);
            assert_eq!(t.count(&t.g.player(A).graveyard, n), 1);
        }
        "Selfless Safewright" => {
            t.prefer = "Bear";
            t.cast(c);
            let id = t.field(A, n);
            assert_eq!(t.g.memory(id).unwrap().chosen_types, ["Bear"]);
            for keyword in ["Hexproof", "Indestructible"] {
                assert!(t.kw(bear, keyword));
                assert!(!t.kw(bot, keyword));
            }
            t.phase(B, Step::Main1);
            assert!(!t.kw(bear, "Hexproof") && !t.kw(bear, "Indestructible"));
        }
        "The Seriema" => {
            add(&mut t, A, Zone::Library, "Isamaru, Hound of Konda");
            add(&mut t, A, Zone::Battlefield, "Isamaru, Hound of Konda");
            add(&mut t, A, Zone::Battlefield, "Rumbling Baloth");
            t.cast(c);
            let ship = t.field(A, n);
            assert_eq!(t.count(&t.g.player(A).hand, "Isamaru, Hound of Konda"), 1);
            let dog = t.field(A, "Isamaru, Hound of Konda");
            assert!(!t.kw(dog, "Indestructible"));
            assert!(!t.kw(ship, "Flying"));
            for other in [dog, t.field(A, "Rumbling Baloth"), bear] {
                let a=t.legal(ship,|a|matches!(a,Action::Activate{choices,..} if choices.tap.contains(&other)||choices.cost_picks.iter().flatten().any(|&id|id==other)));
                t.run(a);
                assert!(t.g.obj(other).tapped);
            }
            t.check_pt(ship, 5, 5);
            assert!(t.kw(dog, "Indestructible") && t.kw(ship, "Flying"));
        }
        "Tsagan, Raider Warlord" => {
            t.cast(c);
            let id = t.field(A, n);
            assert_eq!(t.g.speed(A), 1);
            for i in 2..=4 {
                t.next();
                t.attack(id);
                t.check_pt(id, 2, 4);
                t.check_pt(bear, 3, 2);
                t.phase(A, Step::Main2);
                assert_eq!(t.g.speed(A), i);
            }
            assert!(t.kw(id, "Deathtouch") && t.kw(bear, "FirstStrike"));
        }
        "Wildfire Devils" => {
            add(&mut t, B, Zone::Graveyard, "Shock");
            add(&mut t, A, Zone::Graveyard, "Shock");
            add(&mut t, B, Zone::Graveyard, "Shock");
            t.prefer = "Shock";
            t.cast(c);
            t.life(40, 38);
            t.next();
            t.life(40, 36);
            assert_eq!(
                t.count(&t.g.player(A).exile, "Shock") + t.count(&t.g.player(B).exile, "Shock"),
                2
            );
        }
        "Wingbright Thief" => {
            let other = add(&mut t, B, Zone::Hand, "Ornithopter");
            let selected = add(&mut t, B, Zone::Hand, "Memnite");
            t.prefer = "Memnite";
            t.cast(c);
            t.phase(B, Step::Main1);
            t.cast(other);
            t.life(40, 40);
            assert!(t.g.player(A).hand.is_empty());
            t.cast(selected);
            t.life(43, 40);
            assert_eq!(t.count(&t.g.player(A).hand, "Forest"), 1);
        }
        "Abhorrent Oculus" => {
            let a = t.legal(c, |a| matches!(a, Action::Cast { .. }));
            t.run(a);
            assert_eq!(t.g.player(A).exile.len(), 6);
            assert!(t.g.player(A).graveyard.is_empty());
            t.phase(B, Step::Upkeep);
            let face =
                *t.g.battlefield
                    .iter()
                    .find(|&&i| t.g.is_face_down(i))
                    .unwrap();
            t.check_pt(face, 2, 2);
            assert_eq!(t.g.player(A).graveyard.len(), 1);
            assert_eq!(t.g.player(A).library.len(), 23);
            assert_eq!(t.g.obj(face).controller, A);
        }
        _ => panic!("unhandled trigger: {n}"),
    }
    assert!(ready(&t.g));
}
