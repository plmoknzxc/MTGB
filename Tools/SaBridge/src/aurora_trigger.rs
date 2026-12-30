use super::*;
use mtg_engine::{decision::Opt, mana::Color, scenario, Event, Zone};

#[derive(Clone)]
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
                Decision::PickNumber { min, max, .. }
                    if self.prefer == "pay two" && min <= 2 && max >= 2 =>
                {
                    Action::PickNumber { n: 2 }
                }
                Decision::Priority { .. } if self.g.cast_window().is_some() => {
                    let id = self.g.cast_window().unwrap().card;
                    self.legal(id, |a| {
                        matches!(
                            a, Action::Cast { choices, .. }
                                if choices.targets.is_empty()
                                    || choices.targets.iter().flatten().any(|x| *x == self.aim)
                        )
                    })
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

    fn spell(&mut self, spell: ObjectId, tgt: Target) {
        self.run(Action::cast(spell, vec![tgt]))
    }
    fn play(&mut self, land: ObjectId) {
        self.run(Action::PlayLand {
            card: land,
            back: false,
        })
    }
    fn hit(&mut self, id: ObjectId) {
        self.attack(id);
        self.phase(A, Step::Main2);
    }
    fn hand(&self, p: PlayerId) -> usize {
        self.g.player(p).hand.len()
    }
    fn dead(&self, p: PlayerId, n: &str) {
        assert_eq!(
            self.count(&self.g.player(p).graveyard, n),
            1,
            "{n} should be in graveyard"
        )
    }
    fn held(&self, p: PlayerId, n: &str) {
        assert_eq!(
            self.count(&self.g.player(p).hand, n),
            1,
            "{n} should be in hand"
        )
    }
    fn activate(&mut self, c: ObjectId) {
        let a = self.legal(c, |a| matches!(a, Action::Activate { .. }));
        self.run(a);
    }
    fn equip(&mut self, c: ObjectId, b: ObjectId) {
        let a = self.legal(c, |a| {
            matches!(
                a, Action::Activate { choices, .. }
                    if choices.targets.iter().flatten().any(|x| *x == Target::Object(b))
            )
        });
        self.run(a);
        assert_eq!(self.g.obj(c).attached_to, Some(b));
    }
    fn granted(&self, p: PlayerId, id: ObjectId) -> bool {
        self.g
            .legal_actions_of_card(p, id)
            .iter()
            .any(|a| matches!(a, Action::Cast { .. } | Action::PlayLand { .. }))
    }
    fn token(&self, kind: &str, p: i32, d: i32) -> ObjectId {
        let id = self.tokens(kind, 1)[0];
        self.check_pt(id, p, d);
        id
    }
    fn army(&self, p: PlayerId) -> Vec<ObjectId> {
        self.g
            .battlefield
            .iter()
            .copied()
            .filter(|&id| self.g.obj(id).token && self.g.obj(id).controller == p)
            .collect()
    }
}

pub(super) fn check(_: Game, r: &Value, db: &mut mtg_engine::CardDb) {
    let n = r["name"].as_str().unwrap();
    // This battlefield belongs only to the isolated trigger scenario. The bridge tests
    // cast the card separately using the ordinary full fixture and the actual menu.
    let library = ["Forest", "Wind Drake", "Shock", "Memnite", "Plains"].repeat(5);
    let mut data = json!({
        "name": "trigger",
        "players": [
            {
                "hand": [n],
                "life": 40,
                "library": library,
                "battlefield": [
                    "Plains", "Island", "Swamp", "Mountain", "Forest", "Wastes",
                    "Runeclaw Bear", "Memnite"
                ],
                "graveyard": ["Walking Corpse", "Shock"]
            },
            {
                "hand": ["Swamp", "Island"],
                "life": 40,
                "library": library,
                "battlefield": ["Rumbling Baloth", "Wind Drake", "Memnite", "Island"],
                "graveyard": ["Runeclaw Bear"]
            }
        ],
        "start": {"turn": 5, "active": 0, "phase": "main1"}
    });
    for _ in 0..3 {
        data["players"][0]["battlefield"]
            .as_array_mut()
            .unwrap()
            .extend(
                ["Plains", "Island", "Swamp", "Mountain", "Forest", "Wastes"].map(|x| json!(x)),
            );
    }
    let origin = match n {
        "Araña, Heart of the Spider"
        | "Archfiend of Despair"
        | "Ardenn, Intrepid Archaeologist"
        | "Ashenmoor Liege"
        | "Augusta, Order Returned"
        | "Automated Warfare System"
        | "Beetle-Headed Merchants"
        | "Blightwing Bandit"
        | "Boarded Window"
        | "Bottled Cloister"
        | "Breathless Knight"
        | "Brotherhood Spy"
        | "Canopy Gargantuan"
        | "Chasm Skulker"
        | "Cradle of Vitality"
        | "Death Charmer"
        | "Death-Priest of Myrkul"
        | "Donatello, Gadget Master"
        | "Eldrazi Mimic"
        | "Elvish Archivist"
        | "Expressive Firedancer"
        | "Fallen Shinobi"
        | "Fiendish Panda"
        | "Fireglass Mentor"
        | "Furnace Scamp"
        | "Galvanizing Tenor"
        | "General Ferrous Rokiric"
        | "Glaring Fleshraker"
        | "Glint Raker"
        | "Golden Sidekick"
        | "Green Goblin, Revenant"
        | "Guardian Sunmare"
        | "Hurska Sweet-Tooth"
        | "Icetill Explorer"
        | "Ingenious Artillerist"
        | "Inti, Seneschal of the Sun"
        | "Jaws of Defeat"
        | "Jötun Owl Keeper"
        | "Kavu Predator"
        | "Koloth, Tribble Hunter"
        | "Kor, Cause of Vengeance"
        | "Kruge, Genesis Seeker"
        | "Lightning Coils"
        | "Manaform Hellkite"
        | "Master's Guidance"
        | "Merry, Warden of Isengard"
        | "Mister Fantastic, Reed Richards"
        | "Mister Gutsy"
        | "Narset, Enlightened Exile"
        | "Narset, Enlightened Master"
        | "Nashi, Moon Sage's Scion"
        | "Oloro, Ageless Ascetic"
        | "Oona's Blackguard"
        | "Packsong Pup"
        | "Prompto Argentum"
        | "Quilled Greatwurm"
        | "Rapacious Guest"
        | "Ravening Warg"
        | "Rielle, the Everwise"
        | "Riverfall Mimic"
        | "Rona, Sheoldred's Faithful"
        | "Rose, Cutthroat Raider"
        | "Sahagin"
        | "Scarlet Witch, Chaotic Avenger"
        | "Seraphic Steed"
        | "Shantotto, Tactician Magician"
        | "Sharding Sphinx"
        | "Shriek, Treblemaker"
        | "Soul Charmer"
        | "Sphinx of False Conclusions"
        | "Stonebinder's Familiar"
        | "Superior Foes of Spider-Man"
        | "Tanuki Transplanter"
        | "Teo, Spirited Glider"
        | "The Indomitable"
        | "The Lord of Pain"
        | "Tivash, Gloom Summoner"
        | "Toothy, Imaginary Friend"
        | "Ukkima, Stalking Shadow"
        | "Vengeful Ancestor"
        | "Virtus the Veiled"
        | "Voracious Bibliophile"
        | "Vraska, Soul of Stone"
        | "Wargling"
        | "Whispering Specter"
        | "Wiccan, Young Avenger" => "battlefield",
        "Archfiend's Vessel"
        | "Auntie's Snitch"
        | "Bloodfeather Phoenix"
        | "Chandra's Phoenix"
        | "Prized Amalgam"
        | "Skyclave Shade"
        | "Vengevine" => "graveyard",
        _ => "hand",
    };
    if origin != "hand" {
        data["players"][0]["hand"] = json!([]);
        data["players"][0][origin]
            .as_array_mut()
            .unwrap()
            .push(json!(n));
    }
    match n {
        "Adéwalé, Breaker of Chains" => {
            data["players"][0]["library"][2] = json!("Assassin Initiate");
        }
        "Imperial Hellkite" => {
            data["players"][0]["library"][2] = json!("Shivan Dragon");
        }
        "Scarlet Witch, Chaotic Avenger" => {
            data["players"][0]["library"][0] = json!("Shock");
        }
        _ => {}
    }
    let g = scenario::build(db, &serde_json::from_value(data).unwrap()).unwrap();
    let mut t = Trial {
        g,
        events: vec![],
        aim: Target::Player(B),
        prefer: "",
        max_targets: false,
    };
    let c = match origin {
        "battlefield" => t.field(A, n),
        "graveyard" => *t.g.player(A).graveyard.last().unwrap(),
        _ => t.g.player(A).hand[0],
    };
    assert_eq!(t.g.obj(c).card.name, n);
    let bear = t.field(A, "Runeclaw Bear");
    let bot = t.field(A, "Memnite");
    let baloth = t.field(B, "Rumbling Baloth");
    let enemy = t.field(B, "Memnite");
    let drake = t.field(B, "Wind Drake");
    let mut add = |t: &mut Trial, p: PlayerId, z: Zone, name: &str| {
        assert!(t.events.is_empty());
        let id = t.g.create_card(
            p,
            db.get(name).unwrap_or_else(|_| panic!("missing db {name}")),
            z,
        );
        t.g.refresh();
        id
    };
    macro_rules! hand {
        ($name:expr) => {
            add(&mut t, A, Zone::Hand, $name)
        };
    }
    macro_rules! field {
        ($name:expr) => {
            add(&mut t, A, Zone::Battlefield, $name)
        };
    }
    macro_rules! grave {
        ($name:expr) => {
            add(&mut t, A, Zone::Graveyard, $name)
        };
    }
    match n {
        "Adéwalé, Breaker of Chains" => {
            t.cast(c);
            t.held(A, "Assassin Initiate");
            assert_eq!(t.g.player(A).library.len(), 24);
        }
        "Aerial Extortionist" => {
            t.aim = Target::Object(enemy);
            t.cast(c);
            assert_eq!(t.count(&t.g.player(B).exile, "Memnite"), 1);
            t.phase(B, Step::Main1);
            let x = t.g.player(B).exile[0];
            assert!(t.granted(B, x));
            let a = t.legal(x, |a| matches!(a, Action::Cast { .. }));
            t.run(a);
            t.held(A, "Forest");
            t.field(B, "Memnite");
        }
        "Aerith Gainsborough" => {
            let hero = field!("Rograkh, Son of Rohgahh");
            let gain = hand!("Life Goes On");
            let kill = hand!("Murder");
            t.cast(c);
            let source = t.field(A, n);
            t.cast(gain);
            t.check_pt(source, 3, 3);
            t.spell(kill, Target::Object(source));
            t.check_pt(hero, 1, 2);
            t.check_pt(bear, 2, 2);
        }
        "Aether Rift" => {
            hand!("Runeclaw Bear");
            t.cast(c);
            t.phase(A, Step::Upkeep);
            assert_eq!(t.hand(A), 0);
            t.dead(A, "Runeclaw Bear");
            assert_eq!(t.g.player(A).life + t.g.player(B).life, 75);
        }
        "Agitator Ant" => {
            t.cast(c);
            t.phase(A, Step::End);
            let ours = [bear, bot, t.field(A, n)];
            let theirs = [baloth, enemy, drake];
            for group in [&ours, &theirs] {
                assert_eq!(
                    group
                        .iter()
                        .map(|&x| t.g.obj(x).counters.values().sum::<i32>())
                        .sum::<i32>(),
                    2
                );
            }
            t.until(|g| g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            assert!(t
                .g
                .clone()
                .submit(B, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
        }
        "Araña, Heart of the Spider" => {
            t.aim = Target::Object(bear);
            t.hit(bear);
            t.check_pt(bear, 3, 3);
            t.life(40, 37);
            assert_eq!(t.g.player(A).exile.len(), 1);
            let x = t.g.player(A).exile[0];
            assert!(t.granted(A, x));
            t.play(x);
            assert!(t.g.player(A).exile.is_empty());
        }
        "Archfiend of Despair" => {
            let shot = hand!("Shock");
            t.spell(shot, Target::Player(B));
            t.life(40, 38);
            t.phase(A, Step::End);
            t.life(40, 36);
        }
        "Ardenn, Intrepid Archaeologist" => {
            let gear = field!("Bone Saw");
            t.aim = Target::Object(bear);
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.g.obj(gear).attached_to, Some(bear));
            t.check_pt(bear, 3, 2);
        }
        "Ashenmoor Liege" => {
            let zombie = field!("Walking Corpse");
            let ogre = field!("Gray Ogre");
            let shot = add(&mut t, B, Zone::Hand, "Shock");
            add(&mut t, B, Zone::Battlefield, "Mountain");
            t.check_pt(zombie, 3, 3);
            t.check_pt(ogre, 3, 3);
            t.check_pt(bear, 2, 2);
            t.phase(B, Step::Main1);
            t.spell(shot, Target::Object(c));
            t.life(40, 36);
            t.dead(A, n);
            t.check_pt(zombie, 2, 2);
        }
        "Atmospheric Greenhouse" => {
            t.cast(c);
            t.check_pt(bot, 2, 2);
            t.check_pt(bear, 3, 3);
            t.check_pt(drake, 2, 2);
        }
        "Augusta, Order Returned" => {
            t.aim = Target::Object(c);
            t.attack(c);
            assert_eq!(t.g.player(A).exile.len(), 1);
            assert_eq!(t.g.player(B).exile.len(), 1);
            t.check_pt(c, 3, 5);
            assert!(!t.g.obj(c).tapped);
        }
        "Auntie's Snitch" => {
            let gob = field!("Goblin Piker");
            t.hit(gob);
            t.held(A, n);
        }
        "Barrowin of Clan Undurr" => {
            t.cast(c);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::RoomEntered { player: A, .. })));
            let source = t.field(A, n);
            t.next();
            t.attack(source);
            t.dead(A, "Walking Corpse");
        }
        "Benthic Criminologists" => {
            t.cast(c);
            t.dead(A, "Memnite");
            t.held(A, "Forest");
        }
        "Boarded Window" => {
            let shot = hand!("Shock");
            let shot2 = hand!("Shock");
            t.spell(shot, Target::Player(A));
            let mut no = t.clone();
            no.phase(A, Step::End);
            assert!(no.g.battlefield.contains(&c));
            no.until(|g| g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            no.run(Action::DeclareAttackers {
                attackers: vec![(baloth, Target::Player(A))],
            });
            no.check_pt(baloth, 3, 4);
            no.check_pt(drake, 2, 2);
            t.spell(shot2, Target::Player(A));
            t.phase(A, Step::End);
            assert_eq!(t.count(&t.g.player(A).exile, n), 1);
        }
        "Bottled Cloister" => {
            hand!("Shock");
            t.phase(B, Step::Upkeep);
            assert_eq!(t.hand(A), 0);
            assert_eq!(t.count(&t.g.player(A).exile, "Shock"), 1);
            t.phase(A, Step::Upkeep);
            assert_eq!(t.hand(A), 2);
            t.held(A, "Shock");
            t.held(A, "Forest");
            assert!(t.g.player(A).exile.is_empty());
        }
        "Bristlebane Battler" => {
            let x = hand!("Ornithopter");
            let y = hand!("Memnite");
            t.cast(c);
            let id = t.field(A, n);
            t.check_pt(id, 1, 1);
            t.cast(x);
            t.check_pt(id, 2, 2);
            t.cast(y);
            t.check_pt(id, 3, 3);
        }
        "Brotherhood Spy" => {
            field!("Virtus the Veiled");
            t.phase(A, Step::BeginCombat);
            t.check_pt(c, 2, 3);
            assert!(!t.g.can_block(drake, c));
            t.phase(B, Step::Upkeep);
            t.check_pt(c, 1, 3);
            assert!(t.g.can_block(drake, c));
        }
        "Candela, Aegis of Adagia" => {
            t.aim = Target::Object(bear);
            t.cast(c);
            t.held(A, "Runeclaw Bear");
            let x = t.g.player(A).hand[0];
            t.cast(x);
            t.check_pt(t.field(A, "Runeclaw Bear"), 3, 3);
        }
        "Canopy Gargantuan" => {
            t.phase(A, Step::Upkeep);
            t.check_pt(c, 7, 7);
            t.check_pt(bear, 4, 4);
            t.check_pt(bot, 2, 2);
            t.check_pt(drake, 2, 2);
        }
        "Captain Marvel, Shooting Star" => {
            t.aim = Target::Object(baloth);
            t.cast(c);
            t.life(44, 44);
            assert_eq!(t.count(&t.g.player(B).exile, "Rumbling Baloth"), 1);
            t.next();
            t.aim = Target::Object(drake);
            t.attack(t.field(A, n));
            t.life(46, 46);
            assert_eq!(t.count(&t.g.player(B).exile, "Wind Drake"), 1);
        }
        "Cradle of Vitality" => {
            let gain = hand!("Life Goes On");
            t.aim = Target::Object(bear);
            t.cast(gain);
            t.life(44, 40);
            t.check_pt(bear, 6, 6);
            t.check_pt(bot, 1, 1);
        }
        "Culvert Ambusher" => {
            for disguised in [false, true] {
                let mut t = t.clone();
                t.aim = Target::Object(drake);
                if disguised {
                    let cast = t.legal(
                        c,
                        |a| matches!(a,Action::Cast{choices,..}if choices.face_down),
                    );
                    t.run(cast);
                    let x = *t.g.battlefield.last().unwrap();
                    assert!(t.g.is_face_down(x));
                    t.activate(x);
                    assert!(!t.g.is_face_down(x));
                    t.check_pt(x, 4, 5);
                } else {
                    t.cast(c);
                }
                t.attack(bear);
                t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
                assert!(t
                    .g
                    .clone()
                    .submit(B, Action::DeclareBlockers { blocks: vec![] })
                    .is_err());
                assert!(t
                    .g
                    .clone()
                    .submit(
                        B,
                        Action::DeclareBlockers {
                            blocks: vec![(baloth, bear)]
                        }
                    )
                    .is_err());
                t.run(Action::DeclareBlockers {
                    blocks: vec![(drake, bear)],
                });
            }
        }
        "Cyclops Superconductor" => {
            let kill = hand!("Murder");
            t.cast(c);
            let x = t.field(A, n);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 3);
            t.spell(kill, Target::Object(x));
            t.dead(A, n);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 0);
            t.life(40, 37);
        }
        "Dawnglade Regent" => {
            t.cast(c);
            assert_eq!(t.g.monarch(), Some(A));
            assert!(t.kw(bear, "Hexproof") && t.kw(bot, "Hexproof") && !t.kw(enemy, "Hexproof"));
            t.phase(A, Step::End);
            t.held(A, "Forest");
        }
        "Death-Priest of Myrkul" => {
            let kill = hand!("Shock");
            t.spell(kill, Target::Object(bot));
            t.phase(A, Step::End);
            t.token("Skeleton", 2, 2);
        }
        "Deluxe Dragster" => {
            grave!("Shock");
            let enemy_spell = add(&mut t, B, Zone::Graveyard, "Divination");
            t.cast(c);
            t.next();
            let id = t.field(A, n);
            t.activate(id);
            t.check_pt(id, 4, 3);
            assert!(!t.g.can_block(drake, id));
            t.aim = Target::Object(enemy_spell);
            let before = t.hand(A);
            t.hit(id);
            assert_eq!(t.hand(A), before + 2);
            assert_eq!(t.count(&t.g.player(B).exile, "Divination"), 1);
        }
        "Demilich" => {
            let x = grave!("Divination");
            t.cast(c);
            t.next();
            t.aim = Target::Object(x);
            let before = t.hand(A);
            t.attack(t.field(A, n));
            assert_eq!(t.count(&t.g.player(A).exile, "Divination"), 1);
            assert_eq!(t.hand(A), before + 2);
        }
        "Devourer of Destiny" => {
            t.aim = Target::Object(drake);
            t.submit(Action::cast(c, vec![]));
            t.until(|g| {
                g.stack.len() == 1
                    && matches!(g.pending(), Decision::Priority { .. })
                    && g.player(B).exile.len() == 1
            });
            assert_eq!(t.count(&t.g.player(B).exile, "Wind Drake"), 1);
            t.until(ready);
            t.field(A, n);
        }
        "Donatello, Gadget Master" => {
            t.aim = Target::Object(bot);
            t.hit(c);
            let x = t.army(A);
            assert_eq!(x.len(), 1);
            assert_eq!(t.g.obj(x[0]).card.name, "Memnite");
            t.check_pt(x[0], 1, 1);
        }
        "Eldrazi Mimic" => {
            let x = hand!("Runeclaw Bear");
            let y = hand!("Ornithopter");
            t.cast(x);
            t.check_pt(c, 2, 1);
            t.cast(y);
            t.check_pt(c, 0, 2);
            t.phase(B, Step::Upkeep);
            t.check_pt(c, 2, 1);
        }
        "Elvish Archivist" => {
            let x = hand!("Memnite");
            let y = hand!("Memnite");
            let z = hand!("Pacifism");
            let w = hand!("Pacifism");
            t.cast(x);
            t.check_pt(c, 2, 3);
            t.cast(y);
            t.check_pt(c, 2, 3);
            t.spell(z, Target::Object(drake));
            t.held(A, "Forest");
            t.spell(w, Target::Object(baloth));
            assert_eq!(t.hand(A), 1);
        }
        "Enigma Thief" => {
            t.aim = Target::Object(drake);
            t.cast(c);
            t.held(B, "Wind Drake");
            assert_eq!(t.hand(B), 3);
            assert!(t.g.battlefield.contains(&baloth));
        }
        "Expressive Firedancer" => {
            let x = hand!("Shock");
            let y = hand!("Lava Axe");
            t.spell(x, Target::Player(B));
            t.check_pt(c, 3, 3);
            assert!(!t.kw(c, "DoubleStrike"));
            t.spell(y, Target::Player(B));
            t.check_pt(c, 4, 4);
            assert!(t.kw(c, "DoubleStrike"));
            t.phase(B, Step::Upkeep);
            t.check_pt(c, 2, 2);
            assert!(!t.kw(c, "DoubleStrike"));
        }
        "Fallen Shinobi" => {
            t.hit(c);
            assert_eq!(t.g.player(B).exile.len(), 2);
            let ex = t.g.player(B).exile.clone();
            for x in ex {
                assert!(t.granted(A, x));
            }
            t.phase(B, Step::Main1);
            t.phase(A, Step::Main1);
            for &x in &t.g.player(B).exile {
                assert!(!t.granted(A, x));
            }
        }
        "Fblthp, Knows the Way" => {
            t.cast_x(c, 2);
            t.check_pt(t.field(A, n), 5, 2);
            assert_eq!(t.hand(A), 2);
            t.held(A, "Forest");
            t.held(A, "Plains");
        }
        "Fell Gravship" => {
            t.prefer = "Wind Drake";
            t.cast(c);
            t.held(A, "Wind Drake");
            assert_eq!(t.g.player(A).library.len(), 22);
            assert_eq!(t.g.player(A).graveyard.len(), 4);
        }
        "Fiendish Panda" => {
            let gain = hand!("Life Goes On");
            let kill = hand!("Murder");
            t.cast(gain);
            t.check_pt(c, 4, 3);
            t.aim = Target::Object(t.g.player(A).graveyard[0]);
            t.spell(kill, Target::Object(c));
            t.field(A, "Walking Corpse");
            t.dead(A, n);
        }
        "Fireglass Mentor" => {
            let x = hand!("Shock");
            let mut no = t.clone();
            no.phase(A, Step::Main2);
            assert!(no.g.player(A).exile.is_empty());
            t.spell(x, Target::Player(B));
            t.phase(A, Step::Main2);
            assert_eq!(t.g.player(A).exile.len(), 2);
            assert_eq!(
                t.g.player(A)
                    .exile
                    .iter()
                    .filter(|&&id| t.granted(A, id))
                    .count(),
                1
            );
            t.next();
            assert!(t.g.player(A).exile.iter().all(|&id| !t.granted(A, id)));
        }
        "Form of the Dinosaur" => {
            t.cast(c);
            t.life(15, 40);
            t.aim = Target::Object(baloth);
            t.phase(A, Step::Upkeep);
            t.life(11, 40);
            t.dead(B, "Rumbling Baloth");
        }
        "Furnace Scamp" => {
            t.hit(c);
            t.life(40, 36);
            t.dead(A, n);
        }
        "Glint Raker" => {
            field!("Darksteel Ingot");
            t.check_pt(c, 4, 3);
            t.hit(c);
            t.life(40, 36);
            t.held(A, "Memnite");
            assert_eq!(t.g.player(A).graveyard.len(), 5);
        }
        "Golden Sidekick" => {
            let x = hand!("Wind Drake");
            let y = hand!("Life Goes On");
            t.cast(y);
            t.cast(x);
            t.check_pt(t.field(A, "Wind Drake"), 6, 6);
        }
        "Great Goblin, Foul-Hearted" => {
            t.cast(c);
            let x = t.token("Army", 3, 3);
            assert!(t.kw(x, "Trample"));
            t.next();
            t.attack(t.field(A, n));
            t.check_pt(x, 6, 6);
        }
        "Green Goblin, Revenant" => {
            hand!("Shock");
            t.attack(c);
            assert_eq!(t.hand(A), 1);
            t.held(A, "Forest");
            assert_eq!(t.count(&t.g.player(A).graveyard, "Shock"), 2);
        }
        "Grovetender Druids" => {
            t.cast(c);
            t.token("Plant", 1, 1);
        }
        "Hideous Taskmaster" => {
            t.aim = Target::Object(baloth);
            t.cast(c);
            assert_eq!(t.g.obj(baloth).controller, A);
            assert!(t.kw(baloth, "Haste") && t.kw(baloth, "Trample"));
            t.phase(B, Step::Upkeep);
            assert_eq!(t.g.obj(baloth).controller, B);
            assert!(!t.kw(baloth, "Haste"));
        }
        "Hoarding Broodlord" => {
            t.prefer = "Wind Drake";
            t.cast(c);
            assert_eq!(t.g.player(A).library.len(), 24);
            let x = t.g.player(A).exile[0];
            assert_eq!(t.g.obj(x).card.name, "Wind Drake");
            assert!(t.granted(A, x));
        }
        "Hurska Sweet-Tooth" => {
            t.attack(c);
            let food = t.tokens("Food", 1)[0];
            t.aim = Target::Object(c);
            t.activate(food);
            t.life(43, 40);
            t.check_pt(c, 6, 6);
            t.phase(B, Step::Upkeep);
            t.check_pt(c, 3, 3);
        }
        "Icetill Explorer" => {
            let x = grave!("Swamp");
            let y = hand!("Plains");
            t.play(x);
            t.dead(A, "Forest");
            t.play(y);
            t.dead(A, "Wind Drake");
            assert_eq!(t.g.player(A).library.len(), 23);
        }
        "Inti, Seneschal of the Sun" => {
            hand!("Island");
            t.aim = Target::Object(c);
            t.hit(c);
            t.check_pt(c, 3, 3);
            assert!(t.kw(c, "Trample"));
            t.dead(A, "Island");
            assert_eq!(t.g.player(A).exile.len(), 1);
            assert!(t.granted(A, t.g.player(A).exile[0]));
        }
        "Jaws of Defeat" => {
            let x = hand!("Runeclaw Bear");
            let y = hand!("Ornithopter");
            t.cast(x);
            t.life(40, 40);
            t.cast(y);
            t.life(40, 38);
        }
        "Jeleva, Nephalia's Scourge" => {
            t.cast(c);
            for player in [A, B] {
                assert_eq!(t.g.player(player).exile.len(), 4);
            }
            t.next();
            t.attack(t.field(A, n));
            t.life(40, 38);
        }
        "Jötun Owl Keeper" => {
            let kill = hand!("Murder");
            t.phase(A, Step::Upkeep);
            assert_eq!(t.g.obj(c).counters.values().sum::<i32>(), 1);
            t.spell(kill, Target::Object(c));
            let bird = t.token("Bird", 1, 1);
            assert!(t.kw(bird, "Flying"));
        }
        "Kavu Predator" => {
            let x = hand!("Swords to Plowshares");
            t.spell(x, Target::Object(baloth));
            t.life(40, 44);
            t.check_pt(c, 6, 6);
        }
        "Koloth, Tribble Hunter" => {
            t.phase(A, Step::End);
            for player in [A, B] {
                let tokens = t.army(player);
                assert_eq!(tokens.len(), 2);
                for tok in tokens {
                    t.check_pt(tok, 2, 1);
                    assert!(t.g.characteristics(tok).types.has_subtype("Tribble"));
                    assert!(t.g.cant_block(tok));
                }
            }
        }
        "Kor, Cause of Vengeance" => {
            t.prefer = "Memnite";
            t.attack(c);
            t.dead(A, "Memnite");
            t.held(A, "Forest");
            t.check_pt(c, 6, 6);
            t.check_pt(bear, 2, 2);
            t.phase(B, Step::Upkeep);
            t.check_pt(c, 4, 4);
        }
        "Krosan Tusker" => {
            t.prefer = "Plains";
            t.activate(c);
            t.dead(A, n);
            t.held(A, "Plains");
            assert_eq!(t.hand(A), 2);
            assert_eq!(t.g.player(A).library.len(), 23);
        }
        "Kruge, Genesis Seeker" => {
            t.attack(c);
            t.check_pt(c, 3, 3);
            t.check_pt(bear, 2, 2);
            t.phase(B, Step::Upkeep);
            t.check_pt(c, 2, 2);
        }
        "Laelia, the Blade Reforged" => {
            t.cast(c);
            let source = t.field(A, n);
            t.hit(source);
            t.check_pt(source, 3, 3);
            t.life(40, 37);
            assert_eq!(t.g.player(A).exile.len(), 1);
            let x = t.g.player(A).exile[0];
            assert!(t.granted(A, x));
            t.play(x);
        }
        "Lightning Coils" => {
            for _ in 0..4 {
                field!("Memnite");
            }
            let wrath = hand!("Wrath of God");
            t.cast(wrath);
            assert_eq!(t.g.obj(c).counters.values().sum::<i32>(), 6);
            t.phase(A, Step::Upkeep);
            assert_eq!(t.g.obj(c).counters.values().sum::<i32>(), 0);
            for x in t.tokens("Elemental", 6) {
                t.check_pt(x, 3, 1);
                assert!(t.kw(x, "Haste"));
            }
            t.phase(A, Step::End);
            assert!(t.army(A).is_empty());
        }
        "Living Laser" => {
            let discard = hand!("Mind Rot");
            hand!("Island");
            hand!("Plains");
            t.cast(c);
            t.spell(discard, Target::Player(A));
            t.attack(t.field(A, n));
            let army = t.army(A);
            assert_eq!(army.len(), 2);
            for id in army {
                t.check_pt(id, 4, 4);
                assert!(t.g.obj(id).tapped);
            }
            t.phase(A, Step::Main2);
            t.life(40, 28);
            t.phase(A, Step::End);
            assert!(t.army(A).is_empty());
        }
        "Lulu, Forgetful Hollyphant" => {
            let x = hand!("Runeclaw Bear");
            let y = hand!("Gray Ogre");
            t.cast(c);
            t.cast(x);
            t.cast(y);
            let id =
                *t.g.battlefield
                    .iter()
                    .rev()
                    .find(|&&i| t.g.obj(i).card.name == "Runeclaw Bear")
                    .unwrap();
            assert!(t.kw(id, "Flying"));
            assert!(!t.kw(t.field(A, "Gray Ogre"), "Flying"));
        }
        "Manaform Hellkite" => {
            let div = hand!("Divination");
            t.cast(div);
            let x = t.token("Dragon", 3, 3);
            assert!(t.kw(x, "Flying") && t.kw(x, "Haste"));
            t.hit(x);
            t.life(40, 37);
            t.phase(A, Step::End);
            assert!(t.army(A).is_empty());
        }
        "Masked Admirers" => {
            let kill = hand!("Murder");
            let x = hand!("Memnite");
            t.cast(c);
            t.held(A, "Forest");
            t.spell(kill, Target::Object(t.field(A, n)));
            t.dead(A, n);
            t.cast(x);
            t.held(A, n);
        }
        "Master Skald" => {
            let x = grave!("Memnite");
            t.aim = Target::Object(x);
            t.prefer = "Walking Corpse";
            t.cast(c);
            t.held(A, "Memnite");
            assert_eq!(t.count(&t.g.player(A).exile, "Walking Corpse"), 1);
        }
        "Master's Guidance" => {
            let x = field!("Rograkh, Son of Rohgahh");
            let y = field!("Isamaru, Hound of Konda");
            t.max_targets = true;
            t.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.run(Action::DeclareAttackers {
                attackers: vec![(x, Target::Player(B)), (y, Target::Player(B))],
            });
            t.check_pt(x, 1, 2);
            t.check_pt(y, 3, 3);
        }
        "Meadowboon" => {
            let kill = hand!("Murder");
            t.aim = Target::Player(A);
            t.cast(c);
            t.check_pt(bear, 2, 2);
            t.spell(kill, Target::Object(t.field(A, n)));
            t.check_pt(bear, 3, 3);
            t.check_pt(bot, 2, 2);
            t.check_pt(enemy, 1, 1);
        }
        "Merry, Warden of Isengard" => {
            let x = hand!("Memnite");
            let y = hand!("Ornithopter");
            t.cast(x);
            let id = t.token("Soldier", 1, 1);
            assert!(t.kw(id, "Lifelink"));
            t.cast(y);
            t.tokens("Soldier", 1);
        }
        "Mister Fantastic, Reed Richards" => {
            let x = hand!("Raise the Alarm");
            t.cast(x);
            t.tokens("Soldier", 2);
            assert_eq!(t.hand(A), 1);
            t.held(A, "Forest");
        }
        "Mister Gutsy" => {
            let gear = hand!("Bone Saw");
            let aura = hand!("Pacifism");
            let kill = hand!("Murder");
            t.cast(gear);
            t.check_pt(c, 2, 2);
            t.spell(aura, Target::Object(enemy));
            t.check_pt(c, 3, 3);
            t.spell(kill, Target::Object(c));
            t.tokens("Junk", 2);
        }
        "Narset, Enlightened Exile" => {
            t.aim = Target::Object(t.g.player(A).graveyard[1]);
            t.attack(c);
            assert_eq!(t.count(&t.g.player(A).exile, "Shock"), 1);
            t.check_pt(c, 4, 5);
            t.check_pt(bear, 3, 3);
        }
        "Narset, Enlightened Master" => {
            t.hit(c);
            assert_eq!(t.g.player(A).exile.len(), 4);
            for &x in &t.g.player(A).exile {
                assert_eq!(t.granted(A, x), t.g.obj(x).card.name == "Shock");
            }
        }
        "Nashi, Moon Sage's Scion" => {
            t.hit(c);
            let first = t.g.player(A).exile[0];
            let second = t.g.player(B).exile[0];
            assert!(t.granted(A, first) && t.granted(A, second));
            t.play(first);
            assert!(!t.granted(A, second));
        }
        "Novel Nunchaku" => {
            t.aim = Target::Object(bear);
            t.submit(Action::cast(c, vec![]));
            t.until(|g| g.stack.iter().any(|s| !s.is_spell()));
            t.aim = Target::Object(drake);
            t.until(ready);
            let gear = t.field(A, n);
            assert_eq!(t.g.obj(gear).attached_to, Some(bear));
            t.check_pt(bear, 3, 3);
            assert!(t.kw(bear, "Trample"));
            assert_eq!(t.g.obj(bear).damage, 2);
            t.dead(B, "Wind Drake");
        }
        "Oloro, Ageless Ascetic" => {
            t.phase(A, Step::Upkeep);
            t.life(42, 39);
            t.held(A, "Forest");
        }
        "Oona's Blackguard" => {
            let x = hand!("Deathcult Rogue");
            t.cast(x);
            let id = t.field(A, "Deathcult Rogue");
            t.check_pt(id, 3, 3);
            t.next();
            let before = t.hand(B);
            t.hit(id);
            assert_eq!(t.hand(B), before - 1);
        }
        "Packsong Pup" => {
            field!("Timber Wolves");
            let kill = hand!("Murder");
            t.phase(A, Step::BeginCombat);
            t.check_pt(c, 2, 2);
            t.spell(kill, Target::Object(c));
            t.life(42, 40);
        }
        "Quiet Disrepair" => {
            t.spell(c, Target::Object(enemy));
            t.phase(A, Step::Upkeep);
            t.dead(B, "Memnite");
            t.dead(A, n);
        }
        "Quilled Greatwurm" => {
            t.hit(bear);
            t.life(40, 38);
            t.check_pt(bear, 4, 4);
            t.check_pt(c, 7, 7);
            t.phase(B, Step::Upkeep);
            t.check_pt(bear, 4, 4);
        }
        "Rapacious Guest" => {
            let kill = hand!("Murder");
            t.hit(bear);
            let x = t.tokens("Food", 1)[0];
            t.activate(x);
            t.check_pt(c, 3, 3);
            t.life(43, 38);
            t.spell(kill, Target::Object(c));
            t.life(43, 35);
        }
        "Reyhan, Last of the Abzan" => {
            let kill = hand!("Murder");
            t.cast(c);
            let x = t.field(A, n);
            t.check_pt(x, 3, 3);
            t.aim = Target::Object(bear);
            t.spell(kill, Target::Object(x));
            t.check_pt(bear, 5, 5);
        }
        "Rielle, the Everwise" => {
            hand!("Island");
            hand!("Forest");
            let discard = hand!("Mind Rot");
            let discard2 = hand!("Mind Rot");
            t.prefer = "Island";
            t.check_pt(c, 1, 3);
            t.spell(discard, Target::Player(A));
            assert_eq!(t.hand(A), 3);
            t.check_pt(c, 2, 3);
            t.spell(discard2, Target::Player(A));
            assert_eq!(t.hand(A), 0);
            t.check_pt(c, 3, 3);
        }
        "Rona, Sheoldred's Faithful" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            t.life(40, 37);
        }
        "Rose, Cutthroat Raider" => {
            t.hit(c);
            let x = t.tokens("Junk", 1)[0];
            let before = t.g.player(A).pool.count(Color::R.index());
            t.activate(x);
            assert_eq!(t.g.player(A).pool.count(Color::R.index()), before + 1);
            assert_eq!(t.g.player(A).exile.len(), 1);
        }
        "Sage of the Skies" => {
            let other = hand!("Memnite");
            t.cast(other);
            t.cast(c);
            let tok = t.army(A);
            assert_eq!(tok.len(), 1);
            assert_eq!(t.g.obj(tok[0]).card.name, n);
            t.check_pt(tok[0], 2, 3);
            assert_eq!(t.count(&t.g.battlefield, n), 2);
        }
        "Scarlet Witch, Chaotic Avenger" => {
            t.hit(c);
            t.life(40, 35);
            assert_eq!(t.g.player(A).exile.len(), 1);
            assert_eq!(t.count(&t.g.player(A).exile, "Shock"), 0);
        }
        "Scouting Hawk" => {
            for _ in 0..25 {
                add(&mut t, B, Zone::Battlefield, "Swamp");
            }
            let total = t.count(&t.g.battlefield, "Plains");
            t.cast(c);
            assert_eq!(t.count(&t.g.battlefield, "Plains"), total + 1);
            assert!(t.g.obj(*t.g.battlefield.last().unwrap()).tapped);
        }
        "Scriv, the Obligator" => {
            t.aim = Target::Object(baloth);
            t.cast(c);
            let x = t.army(A);
            assert_eq!(x.len(), 1);
            assert_eq!(t.g.obj(x[0]).attached_to, Some(baloth));
            t.phase(B, Step::Main1);
            t.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.run(Action::DeclareAttackers {
                attackers: vec![(baloth, Target::Player(A))],
            });
            t.life(40, 38);
        }
        "Scrutiny of the Guildpact" => {
            let x = hand!("Wind Drake");
            t.cast(c);
            t.cast(x);
            let id = t.field(A, "Wind Drake");
            t.check_pt(id, 3, 3);
            t.token("Detective", 3, 3);
        }
        "Sharding Sphinx" => {
            t.hit(bot);
            let x = t.token("Thopter", 1, 1);
            assert!(t.kw(x, "Flying"));
            t.life(40, 39);
        }
        "Shriek, Treblemaker" => {
            let x = hand!("Shock");
            let y = hand!("Shock");
            t.spell(x, Target::Object(enemy));
            t.life(40, 39);
            t.aim = Target::Object(baloth);
            t.next();
            assert!(!t.g.player(A).hand.contains(&y));
            t.held(A, "Forest");
            assert!(t.kw(baloth, "CantBlock"));
            t.attack(bear);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            assert!(t
                .g
                .clone()
                .submit(
                    B,
                    Action::DeclareBlockers {
                        blocks: vec![(baloth, bear)]
                    }
                )
                .is_err());
            t.run(Action::DeclareBlockers {
                blocks: vec![(drake, bear)],
            });
            t.phase(B, Step::Upkeep);
            assert!(!t.kw(baloth, "CantBlock"));
        }
        "Skyclave Shade" => {
            let land = hand!("Island");
            assert!(!t.granted(A, c));
            t.play(land);
            assert!(t.granted(A, c));
            let a = t.legal(c, |a| matches!(a, Action::Cast { .. }));
            t.run(a);
            t.field(A, n);
        }
        "Sphinx of False Conclusions" => {
            let kill = hand!("Murder");
            t.prefer = "Forest";
            t.attack(c);
            t.dead(A, "Forest");
            t.spell(kill, Target::Object(c));
            let ids = t.army(A);
            assert_eq!(ids.len(), 1);
            assert_eq!(t.g.obj(ids[0]).card.name, n);
            t.check_pt(ids[0], 4, 2);
        }
        "Stark's Ingenuity" => {
            t.prefer = "pay two";
            t.spell(c, Target::Object(bear));
            assert_eq!(t.hand(A), 2);
            let x = t.hand(A) as i32;
            t.check_pt(bear, 2 + x, 2 + x);
        }
        "Stonebinder's Familiar" => {
            let x = hand!("Swords to Plowshares");
            let y = hand!("Swords to Plowshares");
            t.spell(x, Target::Object(drake));
            t.check_pt(c, 2, 2);
            t.spell(y, Target::Object(baloth));
            t.check_pt(c, 2, 2);
        }
        "Sunspine Lynx" => {
            field!("Darksteel Citadel");
            for _ in 0..2 {
                add(&mut t, B, Zone::Battlefield, "Darksteel Citadel");
            }
            let gain = hand!("Life Goes On");
            t.cast(c);
            t.life(39, 38);
            t.cast(gain);
            t.life(39, 38);
        }
        "Superior Foes of Spider-Man" => {
            let x = hand!("Lava Axe");
            let y = hand!("Lava Axe");
            t.spell(x, Target::Player(B));
            let z = t.g.player(A).exile[0];
            assert!(t.granted(A, z));
            t.spell(y, Target::Player(B));
            assert!(!t.granted(A, z));
            assert!(t.granted(A, t.g.player(A).exile[1]));
        }
        "Tanuki Transplanter" => {
            t.attack(c);
            assert_eq!(t.g.player(A).pool.count(Color::G.index()), 2);
            t.phase(A, Step::Main2);
            assert_eq!(t.g.player(A).pool.count(Color::G.index()), 2);
            t.phase(B, Step::Upkeep);
            assert_eq!(t.g.player(A).pool.total(), 0);
        }
        "Teo, Spirited Glider" => {
            hand!("Shock");
            t.prefer = "Shock";
            t.aim = Target::Object(bear);
            t.attack(c);
            assert_eq!(t.count(&t.g.player(A).graveyard, "Shock"), 2);
            t.held(A, "Forest");
            t.check_pt(bear, 3, 3);
        }
        "The Indomitable" => {
            // Crew 3 needs both the bear and the Memnite on this board.
            let mut crew = t.clone();
            crew.activate(c);
            crew.check_pt(c, 6, 6);
            assert!(crew.g.obj(bear).tapped && crew.g.obj(bot).tapped);
            t.hit(bear);
            t.held(A, "Forest");
            t.life(40, 38);
        }
        "The Lord of Pain" => {
            let x = hand!("Wind Drake");
            let y = hand!("Runeclaw Bear");
            t.cast(x);
            t.life(40, 37);
            t.cast(y);
            t.life(40, 37);
        }
        "Tivash, Gloom Summoner" => {
            let x = hand!("Life Goes On");
            t.cast(x);
            t.life(44, 40);
            t.phase(A, Step::End);
            t.life(40, 40);
            let id = t.token("Demon", 4, 4);
            assert!(t.kw(id, "Flying"));
        }
        "Treebeard, Gracious Host" => {
            t.cast(c);
            let x = t.tokens("Food", 2)[0];
            let tree = t.field(A, n);
            t.aim = Target::Object(tree);
            t.activate(x);
            t.life(43, 40);
            t.check_pt(tree, 3, 8);
        }
        "Ukkima, Stalking Shadow" => {
            let x = hand!("Unsummon");
            assert!(!t.g.can_block(drake, c));
            t.spell(x, Target::Object(c));
            t.held(A, n);
            t.life(42, 38);
        }
        "Vengevine" => {
            let x = hand!("Memnite");
            let y = hand!("Ornithopter");
            t.cast(x);
            t.dead(A, n);
            t.cast(y);
            let v = t.field(A, n);
            t.hit(v);
            t.life(40, 36);
        }
        "Virtus the Veiled" => {
            t.hit(c);
            t.life(40, 19);
        }
        "Voracious Bibliophile" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            t.held(A, "Forest");
            t.life(40, 38);
        }
        "Vraska, Soul of Stone" => {
            let x = hand!("Shock");
            assert!(t.kw(bot, "Vigilance"));
            t.spell(x, Target::Player(B));
            let tok = t.token("Treasure", 1, 1);
            assert!(t.kw(tok, "Vigilance"));
        }
        "Ward of Lights" => {
            t.spell(c, Target::Object(bear));
            assert_eq!(t.g.obj(t.field(A, n)).attached_to, Some(bear));
            assert!(format!("{:?}", t.g.card_view(bear).keywords).contains("Protection"));
            t.phase(B, Step::Main1);
            t.field(A, n);
        }
        "Warrior's Blades" => {
            t.cast(c);
            t.life(43, 37);
            let x = t.field(A, n);
            t.equip(x, bear);
            t.check_pt(bear, 4, 3);
        }
        "Whispering Specter" => {
            t.hit(c);
            t.life(40, 40);
            t.dead(A, n);
            assert_eq!(t.hand(B), 1);
            assert_eq!(t.g.player(B).counters.values().sum::<i32>(), 1);
        }
        "Wiccan, Young Avenger" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            let id = t.g.player(A).exile[0];
            assert!(t.granted(A, id));
            t.next();
            assert!(!t.granted(A, id));
        }
        "Wildwood Escort" => {
            let kill = hand!("Murder");
            t.aim = Target::Object(t.g.player(A).graveyard[0]);
            t.cast(c);
            t.held(A, "Walking Corpse");
            t.spell(kill, Target::Object(t.field(A, n)));
            assert_eq!(t.count(&t.g.player(A).exile, n), 1);
        }
        "Automated Warfare System" | "Beetle-Headed Merchants" => {
            t.prefer = "Memnite";
            t.attack(c);
            t.dead(A, "Memnite");
            t.held(A, "Forest");
            if n.starts_with("Beetle") {
                t.check_pt(c, 6, 5)
            }
        }
        "Bloodfeather Phoenix" | "Chandra's Phoenix" => {
            let shot = hand!("Shock");
            t.spell(shot, Target::Player(B));
            t.life(40, 38);
            if n == "Bloodfeather Phoenix" {
                let x = t.field(A, n);
                assert!(t.kw(x, "Haste"));
                t.hit(x);
                t.life(40, 36);
                t.phase(B, Step::Upkeep);
                assert!(!t.kw(x, "Haste"));
            } else {
                t.held(A, n);
            }
        }
        "Archfiend's Vessel" | "Breathless Knight" | "Prized Amalgam" => {
            let z = hand!("Zombify");
            let target = if n == "Archfiend's Vessel" {
                c
            } else {
                t.g.player(A).graveyard[0]
            };
            t.spell(z, Target::Object(target));
            match n {
                "Archfiend's Vessel" => {
                    assert_eq!(t.count(&t.g.player(A).exile, n), 1);
                    assert!(t.kw(t.token("Demon", 5, 5), "Flying"));
                }
                "Breathless Knight" => t.check_pt(c, 3, 3),
                _ => {
                    t.dead(A, n);
                    t.phase(A, Step::End);
                    let x = t.field(A, n);
                    assert!(t.g.obj(x).tapped);
                }
            }
        }
        "Casting of Bones" | "Death Watch" | "One with the Kami" | "Tezzeret's Touch" => {
            let kill = hand!("Murder");
            let x = match n {
                "Death Watch" => baloth,
                "Tezzeret's Touch" => bot,
                _ => bear,
            };
            t.spell(c, Target::Object(x));
            assert_eq!(t.g.obj(t.field(A, n)).attached_to, Some(x));
            if x == bot {
                t.check_pt(x, 5, 5)
            }
            t.spell(kill, Target::Object(x));
            t.dead(A, n);
            match n {
                "Casting of Bones" => {
                    assert_eq!(t.hand(A), 2);
                    assert_eq!(t.g.player(A).library.len(), 22);
                    assert_eq!(t.g.player(A).graveyard.len(), 6);
                }
                "Death Watch" => t.life(44, 36),
                "One with the Kami" => {
                    for x in t.tokens("Spirit", 2) {
                        t.check_pt(x, 1, 1)
                    }
                }
                _ => {
                    t.held(A, "Memnite");
                }
            }
        }
        "Chasm Skulker" | "Toothy, Imaginary Friend" => {
            let draw = hand!("Divination");
            let kill = hand!("Murder");
            t.cast(draw);
            t.check_pt(c, 3, 3);
            t.spell(kill, Target::Object(c));
            t.dead(A, n);
            if n == "Chasm Skulker" {
                for x in t.tokens("Squid", 2) {
                    t.check_pt(x, 1, 1);
                    assert!(!t.g.can_block(drake, x));
                }
            } else {
                assert_eq!(t.hand(A), 4);
                assert_eq!(t.g.player(A).library.len(), 21);
            }
        }
        "Death Charmer" | "Soul Charmer" => {
            t.attack(c);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            t.run(Action::DeclareBlockers {
                blocks: vec![(baloth, c)],
            });
            t.phase(A, Step::Main2);
            t.dead(A, n);
            assert_eq!(t.g.obj(baloth).damage, 2);
            if n == "Soul Charmer" {
                t.life(42, 40)
            } else {
                t.life(40, 38)
            }
        }
        "General Ferrous Rokiric" | "Riverfall Mimic" => {
            let x = hand!("Goblin Electromancer");
            let y = hand!("Wind Drake");
            t.cast(y);
            assert!(t.army(A).is_empty());
            t.cast(x);
            if n == "Riverfall Mimic" {
                t.check_pt(c, 3, 3);
                assert!(!t.g.can_block(drake, c));
                t.phase(B, Step::Upkeep);
                t.check_pt(c, 2, 1)
            } else {
                t.token("Golem", 4, 4);
            }
        }
        "Glaring Fleshraker" | "Ingenious Artillerist" => {
            let x = hand!("Memnite");
            t.cast(x);
            if n == "Glaring Fleshraker" {
                t.token("Spawn", 0, 1);
                t.life(40, 38)
            } else {
                t.life(40, 39)
            }
        }
        "Grief Tyrant" | "Soulstinger" => {
            let kill = hand!("Murder");
            t.prefer = "Soulstinger";
            t.aim = Target::Object(c);
            t.submit(Action::cast(c, vec![]));
            t.until(|g| matches!(g.pending(), Decision::PickTargets { .. }) || ready(g));
            t.aim = Target::Object(t.field(A, n));
            t.until(ready);
            let id = t.field(A, n);
            let p = if n == "Soulstinger" { 2 } else { 4 };
            t.check_pt(id, p, if p == 2 { 3 } else { 4 });
            t.aim = Target::Object(baloth);
            t.spell(kill, Target::Object(id));
            if p == 2 {
                t.check_pt(baloth, 2, 2)
            } else {
                t.dead(B, "Rumbling Baloth")
            }
        }
        "Heart-Piercer Manticore" | "Killmonger, Scourge of Wakanda" => {
            t.prefer = "Runeclaw Bear";
            if n.starts_with("Killmonger") {
                t.aim = Target::Object(baloth)
            }
            t.cast(c);
            t.dead(A, "Runeclaw Bear");
            if n.starts_with("Killmonger") {
                t.dead(B, "Rumbling Baloth");
                t.check_pt(t.field(A, n), 5, 4)
            } else {
                t.life(40, 38)
            }
        }
        "Bant Sojourners" | "Grixis Sojourners" | "Jund Sojourners" | "Naya Sojourners"
        | "Warped Tusker" => {
            let kill = hand!("Murder");
            for cycled in [true, false] {
                let mut t = t.clone();
                t.aim = match n {
                    "Grixis Sojourners" => Target::Object(t.g.player(B).graveyard[0]),
                    "Naya Sojourners" => Target::Object(bear),
                    _ => Target::Player(B),
                };
                if cycled {
                    t.activate(c);
                    t.held(A, "Forest")
                } else {
                    if n == "Warped Tusker" {
                        t.submit(Action::cast(c, vec![]));
                        t.until(|g| {
                            g.stack.len() == 1
                                && matches!(g.pending(), Decision::Priority { .. })
                                && g.battlefield.iter().any(|&id| g.obj(id).token)
                        });
                        t.token("Spawn", 0, 1);
                        t.until(ready);
                    } else {
                        t.cast(c);
                    }
                    let x = t.field(A, n);
                    t.spell(kill, Target::Object(x))
                }
                t.dead(A, n);
                match n {
                    "Grixis Sojourners" => {
                        assert_eq!(t.count(&t.g.player(B).exile, "Runeclaw Bear"), 1)
                    }
                    "Bant Sojourners" => {
                        t.token("Soldier", 1, 1);
                    }
                    "Naya Sojourners" => t.check_pt(bear, 3, 3),
                    "Warped Tusker" => {
                        t.token("Spawn", 0, 1);
                    }
                    _ => t.life(40, 39),
                }
            }
        }
        "Mask of Griselbrand" | "Forebear's Blade" => {
            let kill = hand!("Murder");
            t.cast(c);
            let gear = t.field(A, n);
            t.equip(gear, bear);
            if n == "Mask of Griselbrand" {
                assert!(t.kw(bear, "Flying") && t.kw(bear, "Lifelink"));
            } else {
                t.check_pt(bear, 5, 2);
                assert!(t.kw(bear, "Trample") && t.kw(bear, "Vigilance"));
            }
            t.aim = Target::Object(bot);
            t.spell(kill, Target::Object(bear));
            if n == "Mask of Griselbrand" {
                t.life(38, 40);
                assert_eq!(t.hand(A), 2);
            } else {
                assert_eq!(t.g.obj(gear).attached_to, Some(bot));
                t.check_pt(bot, 4, 1);
            }
        }
        "Prompto Argentum" | "Sahagin" | "Shantotto, Tactician Magician" => {
            let x = hand!("Shock");
            let y = hand!("Lava Axe");
            t.spell(x, Target::Player(B));
            if n == "Sahagin" {
                t.check_pt(c, 1, 3);
                assert!(t.g.can_block(drake, c));
            } else if n.starts_with("Shantotto") {
                t.check_pt(c, 1, 4);
                assert_eq!(t.hand(A), 1);
            } else {
                t.tokens("Treasure", 0);
            }
            t.spell(y, Target::Player(B));
            match n {
                "Sahagin" => {
                    t.check_pt(c, 2, 4);
                    assert!(!t.g.can_block(drake, c));
                    t.phase(B, Step::Upkeep);
                    t.check_pt(c, 2, 4);
                    assert!(t.g.can_block(drake, c));
                }
                "Prompto Argentum" => {
                    t.tokens("Treasure", 1);
                }
                _ => {
                    t.check_pt(c, 6, 4);
                    t.held(A, "Forest");
                    t.phase(B, Step::Upkeep);
                    t.check_pt(c, 0, 4);
                }
            }
        }
        "Ravening Warg" | "Wargling" => {
            let x = field!("Rumbling Baloth");
            t.attack(c);
            if n == "Ravening Warg" {
                t.life(42, 40)
            } else {
                t.check_pt(c, 3, 2);
                for id in [bear, c, bot, x] {
                    assert!(t.kw(id, "Trample"))
                }
                t.phase(B, Step::Upkeep);
                t.check_pt(c, 2, 2);
                assert!(!t.kw(bear, "Trample"));
            }
        }
        "Rosethorn Halberd" | "Shining Armor" | "Skyclave Pick-Axe" => {
            let (x, p, d) = match n {
                "Shining Armor" => (field!("Silver Knight"), 2, 4),
                "Skyclave Pick-Axe" => (bear, 2, 2),
                _ => (bear, 4, 3),
            };
            let land = hand!("Island");
            t.aim = Target::Object(x);
            t.cast(c);
            assert_eq!(t.g.obj(t.field(A, n)).attached_to, Some(x));
            t.check_pt(x, p, d);
            if n == "Shining Armor" {
                assert!(t.kw(x, "Vigilance"));
            } else if n == "Skyclave Pick-Axe" {
                t.play(land);
                t.check_pt(x, 4, 4);
                t.phase(B, Step::Upkeep);
                t.check_pt(x, 2, 2);
            }
        }
        "Ainok Survivalist"
        | "Essence of Antiquity"
        | "Granite Witness"
        | "Icefeather Aven"
        | "Imperial Hellkite"
        | "Tribal Forcemage" => {
            let face = t.legal(
                c,
                |a| matches!(a,Action::Cast{choices,..} if choices.face_down),
            );
            t.run(face);
            let x = *t.g.battlefield.last().unwrap();
            assert!(t.g.is_face_down(x));
            t.check_pt(x, 2, 2);
            t.aim = Target::Object(if n == "Ainok Survivalist" {
                enemy
            } else {
                drake
            });
            t.prefer = "Bear";
            t.activate(x);
            assert!(!t.g.is_face_down(x));
            match n {
                "Ainok Survivalist" => {
                    t.dead(B, "Memnite");
                    t.check_pt(x, 3, 2);
                }
                "Essence of Antiquity" => {
                    assert!(
                        t.kw(bear, "Hexproof")
                            && t.kw(bot, "Hexproof")
                            && t.kw(x, "Hexproof")
                            && !t.kw(drake, "Hexproof")
                    );
                    t.phase(B, Step::Upkeep);
                    assert!(!t.kw(bear, "Hexproof"));
                }
                "Granite Witness" => assert!(t.g.obj(drake).tapped),
                "Icefeather Aven" => t.held(B, "Wind Drake"),
                "Imperial Hellkite" => t.held(A, "Shivan Dragon"),
                _ => {
                    t.check_pt(bear, 4, 4);
                    assert!(t.kw(bear, "Trample"));
                    t.check_pt(bot, 1, 1);
                    t.phase(B, Step::Upkeep);
                    t.check_pt(bear, 2, 2);
                }
            }
        }
        "Alela, Cunning Conqueror" | "Blightwing Bandit" => {
            let x = hand!("Shock");
            let y = hand!("Shock");
            if n.starts_with("Alela") {
                t.cast(c);
            }
            t.phase(B, Step::Upkeep);
            t.submit(Action::Pass);
            t.spell(x, Target::Player(B));
            t.submit(Action::Pass);
            t.spell(y, Target::Player(B));
            if n.starts_with("Alela") {
                let pixie = t.token("Faerie", 1, 1);
                assert!(t.kw(pixie, "Flying"));
                t.phase(A, Step::Main1);
                t.aim = Target::Object(baloth);
                t.hit(pixie);
                t.until(|g| {
                    g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. })
                });
                assert!(t
                    .g
                    .clone()
                    .submit(B, Action::DeclareAttackers { attackers: vec![] })
                    .is_err());
            } else {
                assert_eq!(t.g.player(B).exile.len(), 1);
                t.phase(A, Step::Main1);
                let x = t.g.player(B).exile[0];
                assert!(t.granted(A, x));
            }
        }
        "Buster Sword" | "Dream-Thief's Bandana" | "Sword of Hearth and Home" => {
            if n == "Buster Sword" {
                hand!("Wind Drake");
            }
            t.cast(c);
            let gear = t.field(A, n);
            t.equip(gear, bot);
            t.aim = Target::Object(bear);
            t.hit(bot);
            match n {
                "Buster Sword" => {
                    t.held(A, "Forest");
                    t.field(A, "Wind Drake");
                    t.life(40, 36);
                }
                "Dream-Thief's Bandana" => {
                    assert_eq!(t.g.player(B).exile.len(), 1);
                    let x = t.g.player(B).exile[0];
                    assert!(t.granted(A, x));
                }
                _ => {
                    assert!(!t.g.battlefield.contains(&bear));
                    t.field(A, "Runeclaw Bear");
                    assert_eq!(t.g.player(A).library.len(), 24);
                    t.life(40, 37);
                }
            }
        }
        "Galvanizing Tenor" | "Vengeful Ancestor" => {
            t.aim = Target::Object(baloth);
            t.attack(c);
            t.until(|g| g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            assert!(t
                .g
                .clone()
                .submit(B, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
            let before = t.g.player(B).life;
            t.run(Action::DeclareAttackers {
                attackers: vec![(baloth, Target::Player(A))],
            });
            assert_eq!(
                t.g.player(B).life,
                before - i32::from(n == "Vengeful Ancestor")
            );
        }
        "Guardian Sunmare" | "Seraphic Steed" => {
            field!("Rumbling Baloth");
            t.prefer = "Memnite";
            t.activate(c);
            t.attack(c);
            if n == "Seraphic Steed" {
                let angel = t.token("Angel", 3, 3);
                assert!(t.kw(angel, "Flying"));
            } else {
                assert_eq!(t.count(&t.g.battlefield, "Memnite"), 3);
                assert_eq!(t.g.player(A).library.len(), 24);
            }
        }
        _ => panic!("unverified trigger {n}"),
    }
}
