//! Local supplemental rules. Independent four-seat regression scenarios.
#![allow(dead_code)]
use mtg_engine::{Action, Decision, Game, ObjectId, PlayerId, Target};
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const C: PlayerId = PlayerId(2);
const D: PlayerId = PlayerId(3);
use mtg_engine::Step;
use mtg_engine::{
    card::Keyword,
    decision::Opt,
    CardDb, Choices, Event,
    Target::{Object as O, Player as P},
    Zone::{self, *},
};
const BEAR: &str = "Runeclaw Bear";
const BALOTH: &str = "Rumbling Baloth";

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
    second: bool,
    dice: Vec<i32>,
    trace: Vec<Event>,
}
impl Table {
    fn new(g: Game) -> Self {
        Self {
            g,
            aim: P(B),
            prefer: "Island",
            optional: true,
            second: false,
            dice: vec![],
            trace: vec![],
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
        let events = self
            .g
            .submit(who, a.clone())
            .unwrap_or_else(|e| panic!("Rejected {a:?} at {:?}: {e:?}", self.g.pending()));
        self.trace.extend_from_slice(&events);
        for e in &events {
            if let Event::DiceRolled {
                player: A,
                sides: 20,
                result,
            } = e
            {
                self.dice.push(*result)
            }
        }
        events
    }
    #[track_caller]
    fn until(&mut self, done: impl Fn(&Game) -> bool) {
        for _ in 0..1200 {
            if done(&self.g) {
                return;
            }

            let a = match self.g.pending() {
                Decision::PickOptions {
                    purpose: mtg_engine::decision::Purpose::ChooseEffect,
                    ref options,
                    ..
                } if self.second && options.len() == 2 => Action::PickOptions { picks: vec![1] },
                Decision::NameCard { .. } => Action::NameCard {
                    name: self.prefer.to_string(),
                },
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

impl Table {
    fn hit(&self, id: ObjectId) -> i32 {
        self.g.card_view(id).damage
    }
    fn land(&mut self, n: &str) {
        self.run(Action::PlayLand {
            card: self.card(n),
            back: false,
        })
    }
}

const TABLE: &[(usize, &str, &[&str])] = &[
    (0, "1996 World Champion", &[]),
    (1, "Andrios, Roaming Explorer", &[]),
    (2, "Anina, Natural Parallelist", &[]),
    (3, "Arboria", &[]),
    (4, "Arvad of the Weatherlight", &[]),
    (5, "Aswan Jaguar", &[]),
    (6, "Backdraft", &[]),
    (
        7,
        "Big Spender",
        &[
            "Arcane Encyclopedia",
            "Daredevil Dragster",
            "Diamond Mare",
            "Filigree Familiar",
            "Fountain of Renewal",
            "Gilded Lotus",
            "Golden Egg",
            "Guild Globe",
            "Heraldic Banner",
            "Honored Heirloom",
            "Key to the City",
            "Prophetic Prism",
            "Stuffed Bear",
            "Treasure Vault",
            "Zephyr Boots",
        ],
    ),
    (8, "Blinding Radiance", &[]),
    (
        9,
        "Blood Age Muster",
        &[
            "Blood Age General",
            "Charging Strifeknight",
            "Fuming Effigy",
            "Pillardrop Warden",
            "Spirit Mascot",
            "Stonebinder's Familiar",
            "Stonebound Mentor",
            "Stone Docent",
            "Stonerise Spirit",
            "Summoned Dromedary",
        ],
    ),
    (10, "Brass Infiniscope", &[]),
    (
        11,
        "Brazen Boarding",
        &["Spyglass Siren", "Staunch Crewmate", "Corsair Captain"],
    ),
    (12, "Bringer of Green Zenith's Twilight", &[]),
    (
        13,
        "Brood Astronomer",
        &[
            "Adagia, Windswept Bastion",
            "Evendo, Waking Haven",
            "Kavaron, Memorial World",
            "Susur Secundi, Void Altar",
            "Uthros, Titanic Godcore",
        ],
    ),
    (
        14,
        "Celestial Vault",
        &[
            "Angel of Destiny",
            "Resplendent Angel",
            "Angel of Vitality",
            "Righteous Valkyrie",
            "Angel of Invention",
            "Angel of Sanctions",
            "Valkyrie Harbinger",
            "Emancipation Angel",
            "Youthful Valkyrie",
            "Resplendent Marshal",
            "Enduring Angel",
            "Sigardian Savior",
            "Serra Angel",
            "Stalwart Valkyrie",
            "Segovian Angel",
        ],
    ),
    (15, "Champions of Archery", &[]),
    (
        16,
        "Charged Conjuration",
        &["Empty the Warrens", "Galvanic Relay", "Grapeshot"],
    ),
    (17, "Command the Chaff", &[]),
    (18, "Cosmic Sovereign", &[]),
    (19, "Daxiver, Izzet Electromancer", &[]),
    (20, "Discord, Lord of Disharmony", &[]),
    (21, "Distract", &[]),
    (22, "Drake Stone", &[]),
    (23, "Dungeon Master", &[]),
    (24, "Ensoul Ring", &[]),
    (25, "Enthrall", &[]),
    (26, "Ersta, Friend to All", &[]),
    (
        27,
        "Experimental Pilot",
        &[
            "Cultivator's Caravan",
            "Bomat Bazaar Barge",
            "Raiders' Karve",
            "Demolition Stomper",
            "Futurist Sentinel",
            "Mechtitan Core",
            "Reckoner Bankbuster",
            "High-Speed Hoverbike",
            "Mindlink Mech",
            "Silent Submersible",
            "Mobile Garrison",
            "Untethered Express",
            "Ovalchase Dragster",
            "Daredevil Dragster",
            "Thundering Chariot",
        ],
    ),
    (30, "Frenemy of the Guildpact", &[]),
    (31, "Frogkin Kidnapper", &[]),
    (32, "Frontier Explorer", &[]),
    (
        33,
        "Garruk, Wrath of the Wilds",
        &[
            "Mosscoat Goriak",
            "Sylvan Brushstrider",
            "Murasa Rootgrazer",
            "Dire Wolf Prowler",
            "Ferocious Pup",
            "Pestilent Wolf",
            "Garruk's Uprising",
            "Dawntreader Elk",
            "Nessian Hornbeetle",
            "Territorial Scythecat",
            "Trufflesnout",
            "Wary Okapi",
            "Scurrid Colony",
            "Barkhide Troll",
            "Underdark Basilisk",
        ],
    ),
    (34, "Geometric Weird", &[]),
    (35, "Goblin Bruiser", &[]),
    (36, "Goblin Polka Band", &[]),
    (37, "Graveyard Dig", &[]),
    (38, "Herald of Vengeance", &[]),
    (39, "Imoen, Trickster Friend", &[]),
    (40, "Incubob", &[]),
    (
        41,
        "Ishkanah, Broodmother",
        &[
            "Twin-Silk Spider",
            "Drider",
            "Brood Weaver",
            "Glowstone Recluse",
            "Gnottvold Recluse",
            "Hatchery Spider",
            "Mammoth Spider",
            "Netcaster Spider",
            "Sentinel Spider",
            "Snarespinner",
            "Sporecap Spider",
            "Spidery Grasp",
            "Spider Spawning",
            "Prey Upon",
            "Arachnoform",
        ],
    ),
    (42, "Joven and Chandler", &[]),
    (43, "Kharis & The Beholder", &[]),
    (44, "Leisure Bicycle", &[]),
    (45, "Lupine Harbingers", &[]),
    (46, "Lydari Druid", &[]),
    (47, "Mirrored Lotus", &[]),
    (48, "Mountain Mover", &[]),
    (49, "Nira, Hellkite Duelist", &[]),
    (50, "Ogre Painbringer", &[]),
    (51, "Orcish Catapult", &[]),
    (52, "Ornate Imitations", &[]),
    (
        53,
        "Oyaminartok, Polar Werebear",
        &[
            "Archipelagore",
            "Junk Winder",
            "Moat Piranhas",
            "Mystic Skyfish",
            "Nadir Kraken",
            "Nezahal, Primal Tide",
            "Pouncing Shoreshark",
            "Pursued Whale",
            "Riptide Turtle",
            "Ruin Crab",
            "Sea-Dasher Octopus",
            "Sigiled Starfish",
            "Spined Megalodon",
            "Stinging Lionfish",
            "Voracious Greatshark",
        ],
    ),
    (54, "P-Joven and Chandler", &[]),
    (55, "Pandora's Box", &[]),
    (
        56,
        "Paradigm Shifter",
        &[
            "Decorum Dissertation",
            "Echocasting Symposium",
            "Germination Practicum",
            "Improvisation Capstone",
            "Restoration Seminar",
        ],
    ),
    (57, "Personal Decoy", &[]),
    (58, "Phila, Unsealed", &[]),
    (59, "Phyrexian Adapter", &[]),
    (60, "Planequake", &[]),
    (61, "Power Struggle", &[]),
    (62, "Puresteel Angel", &[]),
    (63, "Rainbow Dash", &[]),
    (64, "Regicide", &[]),
    (
        65,
        "Relics of the Rubblebelt",
        &[
            "Azorius Signet",
            "Boros Signet",
            "Dimir Signet",
            "Golgari Signet",
            "Gruul Signet",
            "Izzet Signet",
            "Orzhov Signet",
            "Rakdos Signet",
        ],
    ),
    (66, "Roalesk, Prime Specimen", &[]),
    (67, "Sarah's Wings", &[]),
    (68, "Season's Beatings", &[]),
    (69, "Shadowheart, Sharran Cleric", &[]),
    (70, "Skyshroud Ambush", &[]),
    (71, "Sojourner's Enforcermite", &[]),
    (72, "Suffocation", &[]),
    (73, "Svega, the Unconventional", &[]),
    (74, "The Battle of Dragon Brothers", &[]),
    (75, "The Cinematic Phoenix", &[]),
    (76, "The Covert Blue Mage", &[]),
    (77, "The Disciple of Nissa", &[]),
    (78, "The Disciple of Vess", &[]),
    (79, "The Grand Tour", &[]),
    (80, "The Keeper of Dark Pacts", &[]),
    (81, "The Keeper of the Yellow Hat", &[]),
    (82, "The Magic Bandit", &[]),
    (83, "The Muckslinger Gang", &[]),
    (
        84,
        "The Mystical Archive",
        &[
            "Abrade",
            "Ad Nauseam",
            "Armageddon",
            "Berserk",
            "Big Score",
            "Bulk Up",
            "Crackle with Power",
            "Deduce",
            "Disdainful Stroke",
            "Empty the Warrens",
            "Force of Will",
            "Giant Growth",
            "Hop to It",
            "Knockout Maneuver",
            "Pick Your Poison",
            "Pongify",
            "Prismatic Ending",
            "Reprieve",
            "Requisition Raid",
            "Shamanic Revelation",
            "Sheoldred's Edict",
            "Smallpox",
            "Stargaze",
            "Stock Up",
            "Zombify",
        ],
    ),
    (85, "The Rebellious Intelligence", &[]),
    (86, "Titanic Pelagosaur", &[]),
    (87, "Tornellan Protector", &[]),
    (88, "Underdark Beholder", &[]),
    (89, "Valko Indorian, Researcher", &[]),
    (90, "Vazal, the Compleat", &[]),
    (91, "War of the Spark", &[]),
    (93, "Wizened Arbiter", &[]),
    (94, "Wrath of Sod", &[]),
    (95, "Xyru Specter", &[]),
    (96, "You're in Command", &[]),
];
const INCOMPLETE: &[usize] = &[];
/// Requires overrides.jsonl, tokens.json and the Booster Tutor rule. Cards with outstanding rules are excluded.
pub fn audit(db: &mut CardDb) {
    for &(i, n, _) in TABLE {
        if !INCOMPLETE.contains(&i) {
            check(i, n, db);
        }
    }
}
/// Explicit opt-in. Requires partial.jsonl and checks only the supported abilities.
pub fn audit_partial(db: &mut CardDb) {
    for &(i, n, _) in TABLE {
        if INCOMPLETE.contains(&i) {
            check(i, n, db);
        }
    }
}
const MEM: &str = "Memnite";
const RING: &str = "Sol Ring";
const DRAKE: &str = "Wind Drake";
fn credit(t: &mut Table) {
    t.g.dev(mtg_engine::DevOp::Mana {
        player: A,
        colors: (0..6).collect(),
        amount: 6,
    })
    .unwrap();
}
fn check_book(t: &Table, book: &[&str], z: Zone) -> ObjectId {
    let p = t.g.player(A);
    let cards = match z {
        Hand => &p.hand,
        Battlefield => &t.g.battlefield,
        Exile => &p.exile,
        _ => unreachable!(),
    };
    let found: Vec<_> = cards
        .iter()
        .copied()
        .filter(|&o| t.g.obj(o).owner == A && book.contains(&t.name(o)))
        .collect();
    assert_eq!(
        found.len(),
        1,
        "missing or unexpected spellbook result in {z:?}"
    );
    found[0]
}
pub fn check(i: usize, n: &str, db: &mut CardDb) {
    let (_, expected, book) = TABLE.iter().find(|(id, _, _)| *id == i).unwrap();
    assert_eq!(n, *expected);
    let mut g = Game::new(4, 143);
    if !book.is_empty() {
        let texts = book
            .iter()
            .map(|x| {
                db.script_text(x)
                    .unwrap_or_else(|| panic!("Missing spellbook card {x}"))
            })
            .collect::<Vec<_>>();
        let lib = CardDb::from_texts(texts.iter().map(String::as_str));
        g.set_card_library(std::sync::Arc::new(mtg_engine::db::CardLibrary::new(lib)));
    }
    let card = g.create_card(A, db.get(n).unwrap(), Hand);
    if i == 0 {
        g.create_card(A, db.get(n).unwrap(), Library);
        g.create_card(B, db.get("Leyline of Sanctity").unwrap(), Battlefield);
    }
    for p in [A, B, C, D] {
        for _ in 0..4 {
            for x in ["Island", BEAR, SHOCK, MEM] {
                g.create_card(p, db.get(x).unwrap(), Library);
            }
        }
        for x in [BEAR, BALOTH, DRAKE, MEM, RING, "Forest"] {
            g.create_card(p, db.get(x).unwrap(), Battlefield);
        }
        for x in [SHOCK, BEAR, "Island"] {
            g.create_card(p, db.get(x).unwrap(), Hand);
        }
        for x in [SHOCK, BEAR] {
            g.create_card(p, db.get(x).unwrap(), Graveyard);
        }
    }
    if i == 48 {
        for _ in 0..2 {
            g.create_card(A, db.get("Mountain").unwrap(), Sideboard);
        }
    }
    if i == 75 {
        for x in [
            "Isamaru, Hound of Konda",
            "Thalia, Guardian of Thraben",
            "Savannah Lions",
            "Thalia, Heretic Cathar",
            "Gaddock Teeg",
            "Kambal, Consul of Allocation",
            "Krenko, Mob Boss",
        ] {
            g.create_card(A, db.get(x).unwrap(), Battlefield);
        }
    }
    if i == 39 || i == 69 {
        for land in ["Plains", "Swamp", "Mountain", "Forest", "Island"] {
            g.create_card(A, db.get(land).unwrap(), Hand);
        }
    }
    if i == 39 {
        g.create_card(A, db.get("Divination").unwrap(), Hand);
    }
    if i == 41 {
        for p in [A, B] {
            g.create_card(p, db.get("Giant Spider").unwrap(), Battlefield);
        }
    }
    if i == 27 {
        g.create_card(A, db.get("Renegade Freighter").unwrap(), Battlefield);
    }
    if matches!(i, 2 | 18 | 52 | 66) {
        let texts = [
            "Savannah Lions",
            "Grizzly Bears",
            "Centaur Courser",
            "Hill Giant",
            "Shock",
            "Forest",
        ]
        .into_iter()
        .map(|x| db.script_text(x).unwrap())
        .collect::<Vec<_>>();
        g.set_card_library(std::sync::Arc::new(mtg_engine::db::CardLibrary::new(
            CardDb::from_texts(texts.iter().map(String::as_str)),
        )));
    }
    if i == 2 {
        g.create_card(A, db.get("Shivan Devastator").unwrap(), Hand);
    }
    if i == 4 || i == 75 {
        g.create_card(
            A,
            db.get(if i == 4 {
                "Isamaru, Hound of Konda"
            } else {
                "Tatyova, Benthic Druid"
            })
            .unwrap(),
            if i == 4 { Hand } else { Graveyard },
        );
    }
    if i == 16 {
        g.create_card(A, db.get("Divination").unwrap(), Hand);
    }
    if i == 62 {
        g.create_card(B, db.get("Vault Skirge").unwrap(), Battlefield);
    }
    if i == 30 {
        g.create_card(B, db.get("Coiling Oracle").unwrap(), Battlefield);
    }
    if i == 82 {
        g.create_card(A, db.get("Gonti, Canny Acquisitor").unwrap(), Battlefield);
        for _ in 0..4 {
            g.create_card(B, db.get("Plains").unwrap(), Library);
        }
        for _ in 0..3 {
            g.create_card(B, db.get(SHOCK).unwrap(), Library);
        }
    }
    if i == 81 {
        for _ in 0..8 {
            g.create_card(A, db.get(SHOCK).unwrap(), Library);
        }
    }
    if i == 32 {
        for x in ["Island", "Plains"] {
            g.create_card(A, db.get(x).unwrap(), Sideboard);
        }
    }
    if i == 78 {
        g.create_card(A, db.get("Garruk Wildspeaker").unwrap(), Hand);
    }
    if i == 77 || i == 78 {
        let pool = ["Liliana Vess", "Nissa, Worldwaker", "Nissa, Vastwood Seer"]
            .map(|x| db.script_text(x).unwrap());
        let mut catalog = CardDb::from_texts(pool.iter().map(String::as_str));
        let ashaya = "ashaya_the_awoken_world";
        catalog.add_token_script(ashaya,"Name:Ashaya, the Awoken World\nManaCost:no cost\nTypes:Legendary Creature Elemental\nPT:4/4\nColors:green\nOracle:\n");
        let lib = mtg_engine::db::CardLibrary::new(catalog);
        g.set_card_library(std::sync::Arc::new(lib));
    }
    if i == 6 {
        g.create_card(A, db.get("Lava Axe").unwrap(), Hand);
    }
    if i == 10 {
        for _ in 0..2 {
            g.create_card(A, db.get("Shivan Devastator").unwrap(), Hand);
        }
    }
    if i == 34 {
        for x in ["Giant Growth", "Lightning Bolt"] {
            g.create_card(A, db.get(x).unwrap(), Hand);
        }
    }
    if i == 91 {
        for p in [A, B, C, D] {
            g.create_card(p, db.get("Walking Corpse").unwrap(), Hand);
            if p != D {
                g.create_card(
                    p,
                    db.get("Shriekdiver").unwrap(),
                    if p == B { Graveyard } else { Hand },
                );
            }
        }
        g.create_card(D, db.get("Nicol Bolas, Dragon-God").unwrap(), Graveyard);
    }
    if i == 64 {
        use mtg_engine::mana::Color;
        g.set_deck_note(
            A,
            n,
            mtg_engine::deck_notes::DeckNote {
                colors: vec![Color::W, Color::B, Color::G],
                ..Default::default()
            },
        );
    }
    if i == 26 {
        g.set_virtual_booster_pool(
            [
                "Savannah Lions",
                BEAR,
                DRAKE,
                RING,
                BALOTH,
                MEM,
                SHOCK,
                "Forest",
                "Mountain",
                "Plains",
                "Swamp",
                "Island",
                "Giant Growth",
                "Divination",
                "Lightning Bolt",
            ]
            .map(|x| db.get(x).unwrap())
            .to_vec(),
        );
    }
    if i == 26 || i == 73 {
        let pool = [
            "Liliana Vess",
            "Booster Tutor",
            "Imperial Recruiter",
            "Worldly Tutor",
            "Enlightened Tutor",
            "Mystical Tutor",
        ]
        .map(|x| db.script_text(x).unwrap());
        g.set_card_library(std::sync::Arc::new(mtg_engine::db::CardLibrary::new(
            CardDb::from_texts(pool.iter().map(String::as_str)),
        )));
    }
    if i == 74 {
        let pool = [
            "Arcades Sabboth",
            "Chromium",
            "Nicol Bolas",
            "Palladia-Mors",
            "Vaevictis Asmadi",
        ]
        .map(|x| db.script_text(x).unwrap());
        g.set_card_library(std::sync::Arc::new(mtg_engine::db::CardLibrary::new(
            CardDb::from_texts(pool.iter().map(String::as_str)),
        )));
    }
    if i == 96 {
        g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
    }
    if i == 15 {
        g.create_card(A, db.get("Isamaru, Hound of Konda").unwrap(), Hand);
    }
    if i == 37 {
        for x in ["Walking Corpse", DRAKE] {
            g.create_card(A, db.get(x).unwrap(), Graveyard);
        }
    }
    if i == 71 {
        for z in [Battlefield, Library] {
            g.create_card(A, db.get("Myr Enforcer").unwrap(), z);
        }
    }
    if i == 59 {
        g.create_card(A, db.get("Progenitor Exarch").unwrap(), Hand);
    }
    if i == 17 {
        g.create_card(B, db.get("Walking Corpse").unwrap(), Sideboard);
        g.create_card(C, db.get("Savannah Lions").unwrap(), Sideboard);
    }
    if i == 24 {
        let x = db.script_text(RING).unwrap();
        g.set_card_library(std::sync::Arc::new(mtg_engine::db::CardLibrary::new(
            CardDb::from_texts([x.as_str()]),
        )));
        g.create_card(A, db.get("Sculpting Steel").unwrap(), Hand);
    }
    if i == 85 {
        let x = db.script_text("Hill Giant").unwrap();
        g.set_card_library(std::sync::Arc::new(mtg_engine::db::CardLibrary::new(
            CardDb::from_texts([x.as_str()]),
        )));
    }
    if i == 63 {
        for _ in 0..4 {
            g.create_card(A, db.get(DRAKE).unwrap(), Battlefield);
        }
    }
    if i == 85 || i == 93 {
        g.create_card(A, db.get("Savannah Lions").unwrap(), Sideboard);
    }
    if i == 87 {
        for x in ["Lava Axe", "Volcanic Hammer"] {
            g.create_card(A, db.get(x).unwrap(), Hand);
        }
    }
    if i == 20 {
        let pool = ["Island", "Savannah Lions"].map(|x| db.script_text(x).unwrap());
        g.set_card_library(std::sync::Arc::new(mtg_engine::db::CardLibrary::new(
            CardDb::from_texts(pool.iter().map(String::as_str)),
        )));
    }

    g.track.turn_first = g.objects.len() as u32;
    g.start_at(3, A, Step::Main1);
    let mut t = Table::new(g);
    credit(&mut t);
    let bear = t.own(BEAR);
    let foe = t.foe(BEAR);
    let ring = t.foe(RING);
    let life = t.life();
    let deck = t.deck(A);
    match i {
        // Ornate Imitations
        52 => {
            assert!(t.g.clone().submit(A, Action::cast(card, vec![])).is_err());
            t.cast(n, Choices { x: 3, ..free() });
            for c in ["Savannah Lions", "Grizzly Bears", "Centaur Courser"] {
                assert!(!t.g.obj(t.own(c)).token);
            }
            assert_eq!(t.board(A, BALOTH).len(), 1);
            return;
        }
        // Leisure Bicycle
        44 => {
            let mut cycle = t.clone();
            cycle.auto(card);
            moved(&cycle.g, card, Graveyard);
            assert_eq!(cycle.deck(A), deck - 1);
        }
        // Brood Astronomer
        13 => {
            let mut skip = t.clone();
            skip.optional = false;
            skip.cast(n, free());
            assert_eq!(skip.board(A, "Forest").len(), 1);
            assert!(!skip
                .g
                .battlefield
                .iter()
                .any(|&x| book.contains(&skip.name(x))));
        }
        // Kharis & The Beholder
        43 => {
            let mut low = t.clone();
            low.g.dev(mtg_engine::DevOp::RigRoll { result: 1 }).unwrap();
            low.cast(n, free());
            assert_eq!(low.stats(bear), (2, 2));
            assert_eq!(low.token(A, "Human").len(), 1);
            let mut high = t.clone();
            high.g
                .dev(mtg_engine::DevOp::RigRoll { result: 18 })
                .unwrap();
            high.cast(n, free());
            assert_eq!(high.stats(bear), (3, 3));
            assert_eq!(high.token(A, "Human").len(), 1);
            t.g.dev(mtg_engine::DevOp::RigRoll { result: 20 }).unwrap();
        }
        // Svega, the Unconventional
        73 => {
            t.aim = O(bear);
        }
        // Bringer of Green Zenith's Twilight
        12 => {
            for (paid, expected, alt) in [
                (4, 4, None),
                (5, 10, None),
                (6, 12, None),
                (0, 10, Some(mtg_engine::decision::AltCast::Static(0))),
            ] {
                let mut test = t.clone();
                test.cast(
                    n,
                    Choices {
                        x: paid,
                        alt,
                        ..free()
                    },
                );
                let x = test.own(n);
                assert_eq!(test.ki(x), expected, "paid {paid}");
                test.g
                    .dev(mtg_engine::DevOp::Move {
                        card: x,
                        zone: Graveyard,
                        bottom: false,
                    })
                    .unwrap();
                test.settle();
                test.find(A, n, Library);
            }
            return;
        }
        // Brazen Boarding
        11 => {
            t.cast(n, one(O(foe)));
            moved(&t.g, foe, Graveyard);
            assert_eq!(check_book(&t, book, Battlefield), t.own("Staunch Crewmate"));
            return;
        }
        // Season's Beatings
        68 => {
            let x = t.foe(BALOTH);
            t.cast(n, one(P(B)));
            assert_eq!(t.hit(bear), 0);
            assert!(t.hit(x) > 0 || !t.g.is_on_battlefield(x) || !t.g.is_on_battlefield(foe));
            return;
        }
        // Mirrored Lotus
        47 => {
            let mut no = t.clone();
            no.optional = false;
            no.cast(n, free());
            for p in [B, C, D] {
                assert!(no.board(p, n).is_empty());
            }
        }
        // The Mystical Archive
        84 => {
            t.play(Action::PlayLand { card, back: false });
            assert!(
                matches!(t.g.pending(),Decision::PickOptions{player:A,purpose:mtg_engine::decision::Purpose::Conjure,ref options,..} if options.len()==3)
            );
            assert!(t.g.stack.is_empty());
            t.settle();
            let hidden = check_book(&t, book, Exile);
            assert!(t.g.knows(A, hidden));
            for p in [B, C, D] {
                assert!(!t.g.knows(p, hidden));
            }
            let x = t.own(n);
            t.activate(x, free());
            assert_eq!(moved(&t.g, hidden, Hand), check_book(&t, book, Hand));
            return;
        }
        // The Keeper of the Yellow Hat
        81 => {
            assert!(t.legal(card).is_empty());
            t.prefer = "Shock";
            for _ in 0..8 {
                t.next();
            }
            credit(&mut t);
        }
        // Herald of Vengeance
        38 => {
            t.phase(D, Step::Main1);
            let dmg = t.find(D, BEAR, Battlefield);
            t.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.run(Action::DeclareAttackers {
                attackers: vec![(dmg, P(A))],
            });
            t.phase(A, Step::Main1);
            assert_eq!(t.life().0, life.0 - 2);
            credit(&mut t);
        }
        // Lupine Harbingers
        45 => {
            let mut regular = t.clone();
            regular.cast(n, free());
            let original = regular.own(n);
            assert_eq!(regular.stats(original), (4, 4));
            assert!(regular.kw(original, Keyword::Trample) && regular.kw(original, Keyword::Haste));
            t.auto(card);
            let x = moved(&t.g, card, Exile);
            for k in 1..=2 {
                t.next();
                let mut check = t.clone();
                credit(&mut check);
                let action = check
                    .legal(x)
                    .into_iter()
                    .find(|x| matches!(x, Action::Cast { .. }))
                    .unwrap();
                check.run(action);
                assert_eq!(check.stats(check.own(n)), (4 + k, 4 + k));
            }
            return;
        }
        // Skyshroud Ambush
        70 => {
            for (a, b, expected) in [
                (t.own(BALOTH), foe, true),
                (bear, foe, false),
                (bear, t.foe(BALOTH), false),
            ] {
                let mut challenge = t.clone();
                challenge.cast(n, Choices::targets(vec![vec![O(a)], vec![O(b)]]));
                assert_eq!(challenge.deck(A), deck - usize::from(expected));
                assert_eq!(challenge.g.is_on_battlefield(a), expected);
            }
            return;
        }
        // The Grand Tour
        79 => {
            t.cast(n, one(O(foe)));
            let mut old = foe;
            for target in [Exile, Hand, Graveyard, Library, Battlefield] {
                let next =
                    t.g.obj(old)
                        .moved_to
                        .unwrap_or_else(|| panic!("missing move to {target:?}"));
                assert_eq!(t.g.last_zone(next), target);
                assert_eq!(t.g.obj(next).owner, B);
                old = next;
            }
            assert!(t.g.is_on_battlefield(old));
            return;
        }
        // War of the Spark
        91 => {
            t.prefer = "Walking Corpse";
        }
        // Regicide
        64 => {
            assert!(t
                .g
                .clone()
                .submit(A, Action::cast(card, vec![O(t.foe(DRAKE))]))
                .is_err());
            t.cast(n, one(O(foe)));
            moved(&t.g, foe, Graveyard);
            return;
        }
        // The Battle of Dragon Brothers
        74 => {
            let mut ugin = t.clone();
            ugin.second = true;
            let hand = ugin.hand(A) - 1;
            ugin.cast(n, free());
            let x = ugin.own(n);
            assert_eq!(
                ugin.g
                    .battlefield
                    .iter()
                    .filter(|&&c| ugin.g.is_face_down(c))
                    .count(),
                3
            );
            ugin.g
                .dev(mtg_engine::DevOp::Counters {
                    card: x,
                    kind: mtg_engine::card::CounterKind::Named("DEFENSE".into()),
                    delta: -6,
                })
                .unwrap();
            ugin.settle();
            assert_eq!(ugin.hand(A), 7);
            assert_eq!(ugin.hand(B), 3);
            assert_eq!(
                ugin.g
                    .battlefield
                    .iter()
                    .filter(|&&c| ugin.g.is_face_down(c))
                    .count(),
                3 + hand
            );
        }
        // You're in Command
        96 => {
            let prev = (0..t.g.objects.len())
                .map(|i| ObjectId(i as u32))
                .find(|&o| t.g.is_commander(o))
                .unwrap();
            assert!(t
                .g
                .clone()
                .submit(A, Action::cast(card, vec![O(foe)]))
                .is_err());
            t.cast(n, one(O(bear)));
            assert!(t.g.is_commander(bear) && !t.g.is_commander(prev));
            return;
        }
        // Suffocation
        72 => {
            assert!(t.legal(card).is_empty());
            t.cast(SHOCK, one(P(A)));
            t.cast(n, free());
            assert_eq!(t.life().0, life.0 - 6);
            assert_eq!(t.deck(A), deck);
            t.phase(B, Step::Upkeep);
            assert_eq!(t.deck(A), deck - 1);
            return;
        }
        // Ensoul Ring
        24 => {
            assert!(t
                .g
                .clone()
                .submit(A, Action::cast(card, vec![O(t.own("Forest"))]))
                .is_err());
            t.cast(n, one(O(bear)));
            assert_eq!(t.g.mana_value_of(bear), 1);
            assert!(t.g.characteristics(bear).colors.is_empty());
            assert_eq!(t.g.characteristics(bear).name, RING);
            assert!(t
                .g
                .characteristics(bear)
                .is(mtg_engine::card::CardType::Artifact));
            assert!(!t
                .g
                .characteristics(bear)
                .is(mtg_engine::card::CardType::Creature));
            let mana =
                t.g.legal_mana_actions(A, &|x| x == bear)
                    .into_iter()
                    .next()
                    .unwrap();
            let old = t.g.player(A).pool.total();
            t.run(mana);
            assert_eq!(t.g.player(A).pool.total(), old + 2);
            t.aim = O(bear);
            t.prefer = RING;
            let original = t.card("Sculpting Steel");
            let stack = t.put_on_stack(original, free());
            t.settle();
            let copy = moved(&t.g, stack, Battlefield);
            assert_eq!(t.g.obj(copy).def.name, RING);
            let aura = t.own(n);
            t.g.dev(mtg_engine::DevOp::Move {
                card: aura,
                zone: Graveyard,
                bottom: false,
            })
            .unwrap();
            t.settle();
            assert_eq!(t.stats(bear), (2, 2));
            assert_eq!(t.g.mana_value_of(bear), 2);
            assert_eq!(t.name(copy), RING);
            return;
        }
        // Graveyard Dig
        37 => {
            let green = t.find(A, BEAR, Graveyard);
            let black = t.find(A, "Walking Corpse", Graveyard);
            let blue = t.find(A, DRAKE, Graveyard);
            assert!(t
                .g
                .clone()
                .submit(A, Action::cast(card, vec![O(blue)]))
                .is_err());
            let mut other = t.clone();
            other.cast(
                n,
                Choices {
                    alt: Some(mtg_engine::decision::AltCast::Cleave),
                    ..one(O(blue))
                },
            );
            moved(&other.g, blue, Hand);
            t.cast(n, Choices::targets(vec![vec![O(green), O(black)]]));
            for x in [green, black] {
                moved(&t.g, x, Hand);
            }
            return;
        }
        // Sojourner's Enforcermite
        71 => {
            let mut cycle = t.clone();
            cycle.auto(card);
            cycle.card("Myr Enforcer");
            let before = t.g.player(A).pool.total();
            t.cast(n, free());
            assert_eq!(t.g.player(A).pool.total(), before - 5);
            return;
        }
        // Champions of Archery
        15 => {
            let mut adv = t.clone();
            let a = adv
                .legal(card)
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..} if choices.face.is_some()))
                .unwrap();
            adv.run(a);
            let commander = (0..adv.g.objects.len())
                .map(|i| ObjectId(i as u32))
                .find(|&o| adv.g.is_commander(o) && adv.g.obj(o).zone == Command)
                .unwrap();
            adv.run(Action::cast(commander, vec![]));
            t = adv;
            t.run(Action::cast(t.find(A, n, Exile), vec![]));
            assert_eq!(t.stats(t.own("Isamaru, Hound of Konda")), (3, 2));
            return;
        }
        // Phyrexian Adapter
        59 => {
            t.cast("Progenitor Exarch", Choices { x: 1, ..free() });
        }
        // Frogkin Kidnapper
        31 => {
            t.prefer = SHOCK;
        }

        // Command the Chaff
        17 => {
            t.cast(n, one(P(B)));
            t.find(A, n, Exile);
            assert_eq!(t.board(A, "Walking Corpse").len(), 1);
            return;
        }
        // Wrath of Sod
        94 => {
            t.cast(n, free());
            for p in [A, B, C, D] {
                let x = t.find(p, BEAR, Battlefield);
                assert_eq!(t.ki(x), 1);
                assert!(t.g.characteristics(x).is(mtg_engine::card::CardType::Land));
                assert!(!t
                    .g
                    .characteristics(x)
                    .is(mtg_engine::card::CardType::Creature));
            }
            let mana =
                t.g.legal_mana_actions(A, &|x| x == bear)
                    .into_iter()
                    .next()
                    .unwrap();
            let old = t.g.player(A).pool.total();
            t.run(mana);
            assert_eq!(t.g.player(A).pool.total(), old + 1);
            assert!(t.g.legal_mana_actions(A, &|x| x == t.own(MEM)).is_empty());
            return;
        }
        // Incubob
        40 => {
            t.cast(n, free());
            let token = t.token(A, "Incubator")[0];
            assert_eq!(t.ki(token), 1);
            t.activate(token, free());
            assert_eq!(t.stats(token), (3, 2));
            assert!(t.g.characteristics(token).types.has_subtype("Phyrexian"));
            let x = t.find(A, n, Graveyard);
            t.run(Action::Cast {
                card: x,
                choices: Choices {
                    flashback: true,
                    ..free()
                },
            });
            assert_eq!(t.life().0, life.0 - 3);
            assert_eq!(t.token(A, "Incubator").len(), 1);
            t.find(A, n, Exile);
            return;
        }
        // Wizened Arbiter
        93 => {
            t.prefer = "Savannah Lions";
        }
        // Backdraft
        6 => {
            let mut none = t.clone();
            none.cast(n, free());
            assert_eq!(none.life(), life);
            t.cast("Lava Axe", one(P(B)));
            t.cast(n, free());
            assert_eq!(t.life(), (life.0 - 2, life.1 - 5));
            return;
        }
        // Orcish Catapult
        51 => {
            let mut ids = vec![];
            for p in [A, B, C, D] {
                for c in [BEAR, BALOTH, DRAKE, MEM] {
                    ids.push(t.find(p, c, Battlefield));
                }
            }
            t.run(Action::Cast {
                card,
                choices: Choices {
                    x: 4,
                    targets: vec![vec![]],
                    ..free()
                },
            });
            assert_eq!(ids.iter().map(|&x| t.ki(x)).sum::<i32>(), 4);
            return;
        }
        // Blinding Radiance
        8 => {
            t.cast(n, free());
            for p in [A, B, C, D] {
                for c in [BEAR, MEM, DRAKE] {
                    assert_eq!(t.g.obj(t.find(p, c, Battlefield)).tapped, p != A);
                }
                assert!(!t.g.obj(t.find(p, BALOTH, Battlefield)).tapped);
            }
            return;
        }
        // Distract
        21 => {
            let land = t.foe("Forest");
            assert!(t.legal(card).iter().all(
                |a| !matches!(a,Action::Cast{choices,..}if choices.targets.contains(&vec![O(foe)]))
            ));
            t.cast(n, one(O(land)));
            assert!(t.g.obj(land).tapped);
            assert_eq!(t.deck(A), deck - 1);
            assert_eq!(t.hand(A), 4);
            return;
        }
        // Enthrall
        25 => {
            let mut one_spell = t.clone();
            one_spell.cast(n, one(P(B)));
            assert_eq!(one_spell.hand(B), 2);
            t.cast(SHOCK, one(P(B)));
            t.cast(n, one(P(B)));
            assert_eq!(t.hand(B), 1);
            assert_eq!(t.hand(C), 3);
            return;
        }
        // 1996 World Champion
        0 => {
            let mut search = t.clone();
            let lib = search.find(A, n, Library);
            assert!(search.legal(lib).is_empty());
            search.phase(B, Step::Upkeep);
            assert!(search.legal(lib).is_empty());
            search.phase(A, Step::Upkeep);
            assert!(search.legal(card).is_empty());
            let hand = search.hand(A);
            let gy = search.g.player(A).graveyard.len();
            let action = search
                .legal(lib)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .expect("upkeep from library");
            search.run(action);
            assert_eq!(search.hand(A), 0);
            assert_eq!(search.g.player(A).graveyard.len(), gy + hand);
            assert_eq!(search.name(*search.g.player(A).library.last().unwrap()), n);
            assert!(search.trace.iter().any(|e|matches!(e,Event::Revealed{player:A,cards} if cards.iter().any(|&c|search.name(c)==n))));
            assert!(search
                .trace
                .iter()
                .any(|e| matches!(e, Event::Shuffled { player: A })));
            t.g.dev(mtg_engine::DevOp::Life {
                player: C,
                life: 13,
            })
            .unwrap();
            t.put_on_stack(card, free());
            t.until(|g| {
                matches!(
                    g.pending(),
                    Decision::PickTargets {
                        purpose: mtg_engine::decision::Purpose::ChoosePlayer,
                        ..
                    }
                )
            });
            if let Decision::PickTargets { options, .. } = t.g.pending() {
                assert_eq!(options, vec![P(C), P(D)]);
            }
            t.run(Action::PickTargets {
                targets: vec![P(C)],
            });
            let champ = t.own(n);
            assert_eq!(t.stats(champ), (13, 13));
            assert!(t.kw(champ, Keyword::Shroud));
            t.cast(SHOCK, one(P(C)));
            assert_eq!(t.stats(champ), (11, 11));
            return;
        }
        // Planequake
        60 => {
            // Synthetic marker only checks dispatch and event ordering. It does not model pack contents.
            let marker = std::sync::Arc::new(
                mtg_engine::card::CardDef::parse(
                    "Name:Plot dispatch probe\nManaCost:1\nTypes:Artifact\nOracle:\n",
                )
                .unwrap(),
            );
            let mut empty = t.clone();
            empty.g.set_virtual_booster_pool(vec![marker.clone()]);
            empty.cast(n, Choices { x: 10, ..free() });
            assert!(!empty
                .trace
                .iter()
                .any(|e| matches!(e, Event::Revealed { .. })));
            assert!(empty.board(A, BEAR).is_empty());
            let mut pack = t.clone();
            assert!(!pack
                .g
                .register_plot_booster(A, "Other", vec![marker.clone()]));
            assert!(pack
                .g
                .register_plot_booster(A, "Uncovered Cavern", vec![marker]));
            assert_eq!(pack.g.sealed_cavern_count(A), 1);
            let mut small = pack.clone();
            small.cast(n, Choices { x: 9, ..free() });
            assert_eq!(small.g.sealed_cavern_count(A), 1);
            pack.cast(n, Choices { x: 10, ..free() });
            assert_eq!(pack.g.sealed_cavern_count(A), 0);
            let dmg = pack
                .trace
                .iter()
                .rposition(|e| matches!(e, Event::Damage { amount: 10, .. }))
                .unwrap();
            let shown=pack.trace.iter().position(|e|matches!(e,Event::Revealed{player:A,cards} if cards.len()==1&&pack.name(cards[0])=="Plot dispatch probe")).unwrap();
            let death = pack
                .trace
                .iter()
                .position(|e| {
                    matches!(
                        e,
                        Event::ZoneChanged {
                            from_zone: Battlefield,
                            to_zone: Graveyard,
                            ..
                        }
                    )
                })
                .unwrap();
            assert!(dmg < shown && shown < death);
            t.cast(n, Choices { x: 2, ..free() });
            for p in [A, B, C, D] {
                assert!(t.board(p, BEAR).is_empty());
                assert!(t.board(p, MEM).is_empty());
                assert_eq!(t.hit(t.find(p, BALOTH, Battlefield)), 2);
                assert_eq!(t.hit(t.find(p, DRAKE, Battlefield)), 0);
            }
            return;
        }
        // Roalesk, Prime Specimen
        66 => {
            let mut fd = t.clone();
            fd.cast(
                n,
                Choices {
                    face_down: true,
                    ..free()
                },
            );
            let host = *fd
                .g
                .battlefield
                .iter()
                .find(|&&x| fd.g.is_face_down(x))
                .unwrap();
            let mut skip = fd.clone();
            skip.optional = false;
            skip.activate(host, free());
            assert!(!skip.g.is_face_down(host));
            assert!(skip.g.battlefield.iter().all(|&x| !skip.g.is_face_down(x)));
            fd.activate(host, free());
            assert_eq!(fd.own(n), host);
            let cloaked = *fd
                .g
                .battlefield
                .iter()
                .find(|&&x| fd.g.is_face_down(x))
                .expect("cloak a creature");
            assert_eq!(fd.g.obj(cloaked).card.name, "Centaur Courser");
            assert_eq!(fd.stats(cloaked), (2, 2));
            assert!(fd.g.knows(A, cloaked));
            assert!(!fd.g.knows(B, cloaked));
            let before = fd.g.player(A).pool.total();
            fd.optional = false;
            let action = fd
                .legal(cloaked)
                .into_iter()
                .find(|a| {
                    let mut check = fd.clone();
                    check.run(a.clone());
                    before == check.g.player(A).pool.total() + 1
                })
                .expect("hybrid ability");
            fd.run(action);
            assert_eq!(fd.stats(cloaked), (3, 3));
            assert!(!fd.g.is_face_down(cloaked));
            assert_eq!(fd.g.player(A).pool.total(), before - 1);
        }
        // Relics of the Rubblebelt
        65 => {
            t.cast(n, free());
            assert!(t.g.obj(check_book(&t, book, Battlefield)).tapped);
            check_book(&t, book, Hand);
            return;
        }
        // Sarah's Wings
        67 => {
            let mut player = t.clone();
            player.cast(n, one(P(B)));
            player.attack(&[bear, t.own(DRAKE)]);
            player.post();
            assert_eq!(player.life().1, life.1 - 2);
            t.cast(n, one(O(bear)));
            assert!(t.kw(bear, Keyword::Flying));
            t.phase(B, Step::Main1);
            assert!(!t.kw(bear, Keyword::Flying));
            return;
        }
        _ => {}
    }
    if i == 54 {
        t.aim = O(bear);
    }
    t.cast(n, free());
    let id = t.own(n);
    match i {
        // Anina, Natural Parallelist
        2 => {
            t.cast("Shivan Devastator", Choices { x: 2, ..free() });
            assert_eq!(t.stats(t.own("Shivan Devastator")), (2, 2));
            assert!(!t.g.obj(t.own("Grizzly Bears")).token);
            t.next();
            let mana =
                t.g.legal_mana_actions(A, &|x| x == id)
                    .into_iter()
                    .next()
                    .unwrap();
            t.run(mana);
            assert_eq!(t.g.player(A).pool.total(), 2);
        }
        // Arvad of the Weatherlight
        4 => {
            t.next();
            t.attack(&[id]);
            t.post();
            t.own("Isamaru, Hound of Konda");
        }
        // Charged Conjuration
        16 => {
            t.next();
            credit(&mut t);
            let before = t.g.player(A).pool.total();
            t.cast("Divination", free());
            assert_eq!(t.g.player(A).pool.total(), before - 2);
            t.activate(id, free());
            moved(&t.g, id, Graveyard);
            check_book(&t, book, Hand);
        }
        // Cosmic Sovereign
        18 => {
            assert!(t.kw(id, Keyword::Flying) && t.kw(id, Keyword::Haste));
            t.activate(id, free());
            assert_eq!(t.stats(id), (4, 4));
            t.phase(A, Step::BeginCombat);
            let c = t.own("Hill Giant");
            assert!(t.kw(c, Keyword::Haste) && !t.g.obj(c).token);
            t.phase(A, Step::End);
            moved(&t.g, c, Exile);
        }
        // Garruk, Wrath of the Wilds
        33 => {
            let mut draft = t.clone();
            draft.act(id, 1, free());
            check_book(&draft, book, Battlefield);
            let mut ult = t.clone();
            ult.g
                .dev(mtg_engine::DevOp::Counters {
                    card: id,
                    kind: mtg_engine::card::CounterKind::loyalty(),
                    delta: 2,
                })
                .unwrap();
            ult.act(id, 2, free());
            assert_eq!(ult.stats(bear), (5, 5));
            assert!(ult.kw(bear, Keyword::Trample));
            t.prefer = BEAR;
            t.activate(id, free());
            let before = t.g.player(A).pool.total();
            t.cast(BEAR, free());
            assert_eq!(t.g.player(A).pool.total(), before - 1);
            assert!(t.board(A, BEAR).iter().any(|&x| t.stats(x) == (3, 3)));
        }
        // Leisure Bicycle
        44 => {
            t.next();
            t.act(
                id,
                1,
                Choices {
                    tap: vec![bear],
                    ..free()
                },
            );
            t.aim = O(bear);
            t.attack(&[id]);
            assert_eq!(t.stats(bear), (3, 3));
            assert_eq!(t.stats(t.own(BALOTH)), (4, 4));
        }
        // Puresteel Angel
        62 => {
            assert!(t.kw(id, Keyword::Flying) && t.kw(id, Keyword::Indestructible));
            assert!(t.board(B, "Vault Skirge").is_empty());
            t.find(B, "Vault Skirge", Exile);
            assert!(t.g.is_on_battlefield(ring));
            t.next();
            t.attack(&[id]);
            t.post();
            credit(&mut t);
            t.g.dev(mtg_engine::DevOp::Life { player: A, life: 1 })
                .unwrap();
            t.cast(SHOCK, one(P(A)));
            assert_eq!(t.life().0, 20);
            assert!(t.g.player(A).graveyard.is_empty());
        }
        // The Cinematic Phoenix
        75 => {
            let mut alt = t.clone();
            alt.g
                .dev(mtg_engine::DevOp::Move {
                    card: id,
                    zone: Graveyard,
                    bottom: false,
                })
                .unwrap();
            alt.settle();
            let gcard = alt.find(A, n, Graveyard);
            let ids = [
                "Isamaru, Hound of Konda",
                "Thalia, Guardian of Thraben",
                "Thalia, Heretic Cathar",
                "Gaddock Teeg",
                "Kambal, Consul of Allocation",
                "Krenko, Mob Boss",
            ]
            .map(|c| alt.own(c));
            alt.play(Action::Activate {
                source: gcard,
                index: 1,
                choices: Choices {
                    cost_picks: vec![ids.to_vec()],
                    ..free()
                },
            });
            alt.until(|g| g.game_over.is_some() || quiet(g));
            assert_eq!(alt.g.game_over, Some(vec![A]));
            t.activate(id, one(O(t.find(A, "Tatyova, Benthic Druid", Graveyard))));
            t.own("Tatyova, Benthic Druid");
        }
        // The Muckslinger Gang
        83 => {
            assert_eq!(t.stats(bear), (5, 5));
            assert_eq!(t.stats(foe), (2, 2));
            assert_eq!(t.stats(t.card(BEAR)), (5, 5));
            t.attack(&[bear]);
            assert_eq!(t.stats(bear), (2, 2));
            t.post();
            assert_eq!(t.stats(bear), (5, 5));
        }
        // Vazal, the Compleat
        90 => {
            assert!(t.kw(id, Keyword::Vigilance) && t.kw(id, Keyword::Trample));
            t.next();
            let mana =
                t.g.legal_mana_actions(A, &|x| x == id)
                    .into_iter()
                    .find(|a| matches!(a, Action::ActivateMana { .. }))
                    .unwrap();
            t.run(mana);
            assert!(t.g.obj(id).tapped && t.g.player(A).pool.total() > 0);
        }
        // Blood Age Muster
        9 => {
            let gy = t.g.player(A).graveyard.clone();
            for c in gy {
                t.g.dev(mtg_engine::DevOp::Move {
                    card: c,
                    zone: Exile,
                    bottom: false,
                })
                .unwrap();
                t.settle();
                let new = check_book(&t, book, Battlefield);
                assert_eq!(t.stats(new), (2, 2));
            }
        }
        // Dungeon Master
        23 => {
            let mut roll = t.clone();
            roll.g
                .dev(mtg_engine::DevOp::RigRoll { result: 12 })
                .unwrap();
            roll.act(id, 1, free());
            assert_eq!(roll.deck(A), deck - 1);
            let mut party = t.clone();
            party
                .g
                .dev(mtg_engine::DevOp::Counters {
                    card: id,
                    kind: mtg_engine::card::CounterKind::loyalty(),
                    delta: 5,
                })
                .unwrap();
            party.act(id, 2, free());
            for (c, pt, kw) in [
                ("Fighter", (3, 3), Keyword::FirstStrike),
                ("Cleric", (1, 1), Keyword::Lifelink),
                ("Rogue", (2, 2), Keyword::Hexproof),
                ("Wizard", (1, 1), Keyword::Flying),
            ] {
                let x = party.token(A, c)[0];
                assert!(party.kw(x, kw));
                assert_eq!(party.stats(x), pt);
            }
            t.activate(id, one(P(B)));
            let x = t.token(B, "Skeleton")[0];
            t.cast(SHOCK, one(O(x)));
            assert_eq!(t.life(), (life.0 + 2, life.1));
            assert_eq!(t.g.player(C).life, life.0 + 2);
        }
        // Ersta, Friend to All
        26 => {
            let mut pack = t.clone();
            pack.prefer = "Booster Tutor";
            let before = pack.hand(A);
            pack.play(Action::Activate {
                source: id,
                index: 1,
                choices: free(),
            });
            pack.until(|g|matches!(g.pending(),Decision::PickCards{player:A,min:1,max:1,ref options,..} if options.len()==15));
            if let Decision::PickCards { options, .. } = pack.g.pending() {
                let chosen = *options
                    .iter()
                    .find(|&&x| pack.name(x) == "Savannah Lions")
                    .unwrap();
                pack.run(Action::PickCards {
                    cards: vec![chosen],
                });
                assert_eq!(pack.card("Savannah Lions"), moved(&pack.g, chosen, Hand));
                assert_eq!(pack.hand(A), before + 1);
                assert!(options
                    .iter()
                    .all(|&x| x == chosen || pack.g.obj(x).zone == Gone));
            }
            let mut copy = t.clone();
            copy.prefer = "Imperial Recruiter";
            copy.act(id, 1, free());
            copy.own("Imperial Recruiter");
            t.activate(id, free());
            let x = t.token(A, "Wizard")[0];
            assert_eq!(t.stats(x), (1, 1));
            assert_eq!(t.g.characteristics(x).colors.len(), 5);
        }
        // Frenemy of the Guildpact
        30 => {
            t.next();
            t.attack(&[id]);
            assert!(!t.g.can_block(t.foe("Coiling Oracle"), id));
            assert!(t.g.can_block(foe, id));
        }
        // Kharis & The Beholder
        43 => {
            assert_eq!(t.stats(bear), (3, 3));
            assert_eq!(t.token(A, "Human").len(), 2);
            assert_eq!(t.board(A, BEAR).len(), 2);
            assert_eq!(t.board(A, n).len(), 1);
        }
        // Mirrored Lotus
        47 => {
            for p in [B, C, D] {
                let tokens = t.board(p, n);
                assert_eq!(tokens.len(), 1);
                assert!(t.g.obj(tokens[0]).token);
                assert_eq!(t.g.clone_origin(tokens[0]), Some(id));
            }
            let total = t.g.player(A).pool.total();
            let mana =
                t.g.legal_mana_actions(A, &|x| x == id)
                    .into_iter()
                    .next()
                    .unwrap();
            t.run(mana);
            assert_eq!(t.g.player(A).pool.total(), total + 3);
            moved(&t.g, id, Exile);
        }
        // Nira, Hellkite Duelist
        49 => {
            assert!(
                t.kw(id, Keyword::Haste) && t.kw(id, Keyword::Flying) && t.kw(id, Keyword::Trample)
            );
            t.g.dev(mtg_engine::DevOp::Life { player: A, life: 1 })
                .unwrap();
            t.cast(SHOCK, one(P(A)));
            assert_eq!(t.life().0, 5);
            assert_eq!(t.deck(A), deck - 3);
        }
        // Personal Decoy
        57 => {
            assert_eq!(t.ki(id), life.0);
            let mut draw = t.clone();
            draw.act(id, 1, free());
            assert_eq!(draw.ki(id), life.0 - 4);
            assert_eq!(draw.deck(A), deck - 1);
            t.activate(id, free());
            assert_eq!(t.life().0, life.0 + 1);
            t.phase(B, Step::Main1);
            assert!(!t.g.can_attack(foe, P(A)));
            assert!(t.g.can_attack(foe, P(C)));
            t.g.dev(mtg_engine::DevOp::Move {
                card: id,
                zone: Graveyard,
                bottom: false,
            })
            .unwrap();
            moved(&t.g, id, Exile);
        }
        // Svega, the Unconventional
        73 => {
            let mut copy = t.clone();
            copy.prefer = "Liliana Vess";
            copy.g
                .dev(mtg_engine::DevOp::Counters {
                    card: id,
                    kind: mtg_engine::card::CounterKind::loyalty(),
                    delta: 2,
                })
                .unwrap();
            copy.act(id, 1, Choices { x: 5, ..free() });
            copy.own("Liliana Vess");
            t.aim = O(id);
            t.land("Island");
            assert_eq!(t.ki(id), 4);
            t.activate(id, free());
            assert_eq!(t.token(A, "Attendee").len(), 1);
        }
        // Brood Astronomer
        13 => {
            let land = check_book(&t, book, Battlefield);
            assert!(t.g.obj(land).tapped);
            assert!(t.board(A, "Forest").is_empty());
        }
        // Frontier Explorer
        32 => {
            t.next();
            credit(&mut t);
            t.activate(id, free());
            let options = t.g.player(A).sideboard.clone();
            let x = options.iter().find(|&&x| !t.legal(x).is_empty()).unwrap();
            assert_eq!(t.name(*x), "Plains");
            t.run(Action::PlayLand {
                card: *x,
                back: false,
            });
            t.own("Plains");
        }
        // Imoen, Trickster Friend
        39 => {
            let mut slow = t.clone();
            let total = slow.g.player(A).pool.total();
            slow.activate(
                id,
                Choices {
                    discard: vec![slow.card("Plains")],
                    ..free()
                },
            );
            assert_eq!(slow.g.player(A).pool.total(), total - 5);
            let mut quick = t.clone();
            quick.cast("Divination", free());
            for (c, land) in ["Plains", "Island", "Swamp", "Mountain", "Forest"]
                .into_iter()
                .enumerate()
            {
                let mut x = quick.clone();
                let total = x.g.player(A).pool.total();
                x.activate(
                    id,
                    Choices {
                        discard: vec![x.card(land)],
                        ..free()
                    },
                );
                assert_eq!(x.g.player(A).pool.total(), total - 2);
                assert_eq!(x.stats(id), (3, 2));
                x.next();
                x.aim = O(foe);
                x.prefer = SHOCK;
                let deck = x.deck(A);
                x.attack(&[id, bear]);
                assert!(!x.g.can_block(foe, id));
                x.post();
                x.find(A, SHOCK, Exile);
                match c {
                    0 => {
                        assert_eq!(x.stats(id), (4, 3));
                        assert_eq!(x.stats(bear), (3, 3));
                    }
                    1 => {
                        assert!(x.g.obj(foe).tapped);
                        x.phase(B, Step::Main1);
                        assert!(x.g.obj(foe).tapped);
                    }
                    2 => assert_eq!(x.token(A, "Zombie").len(), 1),
                    3 => {
                        assert_eq!(x.g.player(D).life, 18);
                        assert_eq!(x.g.player(B).life, 13);
                    }
                    _ => {
                        assert_eq!(x.deck(A), deck - 1);
                        x.land("Island");
                        x.land("Plains");
                    }
                }
            }
            t.next();
            let mut both = t.clone();
            both.attack(&[id, bear]);
            assert!(both.g.can_block(foe, id));
            t.attack(&[id]);
            assert!(!t.g.can_block(foe, id));
        }
        // Mountain Mover
        48 => {
            assert_eq!(t.g.table_underneath(id).len(), 1);
            t.activate(
                id,
                Choices {
                    tap: vec![t.own(BALOTH)],
                    ..free()
                },
            );
            t.attack(&[id]);
            t.post();
            assert_eq!(t.life().1, life.1 - 5);
            assert!(t.g.player(A).exile.is_empty());
            assert_eq!(t.g.table_underneath(id).len(), 2);
            assert!(t.g.player(A).sideboard.is_empty());
            t.g.dev(mtg_engine::DevOp::Move {
                card: id,
                zone: Graveyard,
                bottom: false,
            })
            .unwrap();
            t.settle();
            assert_eq!(t.board(A, "Mountain").len(), 2);
            assert!(t.g.table_underneath(id).is_empty());
        }
        // Oyaminartok, Polar Werebear
        53 => {
            assert!(t.kw(id, Keyword::Hexproof));
            t.next();
            t.attack(&[id]);
            t.post();
            assert!(!t.kw(id, Keyword::Hexproof));
            let food = t.token(A, "Food")[0];
            credit(&mut t);
            t.activate(
                id,
                Choices {
                    sacrifice: vec![food],
                    ..free()
                },
            );
            check_book(&t, book, Hand);
            t.next();
            assert!(!t.kw(id, Keyword::Hexproof));
        }
        // Rainbow Dash
        63 => {
            let mut low = t.clone();
            low.attack(&[id, low.own(DRAKE), bear]);
            assert_eq!(low.g.coolness_percent(A), 40);
            assert!(low.g.player(A).counters.is_empty());
            low.next();
            let before = low.hand(A);
            low.run(
                low.g
                    .legal_mana_actions(A, &|x| x == id)
                    .into_iter()
                    .next()
                    .unwrap(),
            );
            assert_eq!(low.hand(A), before);
            assert_eq!(low.g.coolness_percent(A), 40);
            let flyers = t.board(A, DRAKE);
            t.attack(&flyers);
            assert_eq!(t.g.coolness_percent(A), 100);
            assert_eq!(t.g.coolness_percent(B), 0);
            let before = t.hand(A);
            t.run(
                t.g.legal_mana_actions(A, &|x| x == id)
                    .into_iter()
                    .next()
                    .unwrap(),
            );
            assert_eq!(t.hand(A), before + 1);
            assert_eq!(t.g.coolness_percent(A), 0);
            assert_eq!(t.g.player(A).pool.total(), 5);
            t.next();
            t.attack(&[id]);
            assert_eq!(t.g.coolness_percent(A), 20);
        }
        // Shadowheart, Sharran Cleric
        69 => {
            assert!(t.kw(id, Keyword::Deathtouch));
            for (c, land) in ["Plains", "Island", "Swamp", "Mountain", "Forest"]
                .into_iter()
                .enumerate()
            {
                let mut x = t.clone();
                let discard = x.card(land);
                let cost = Choices {
                    discard: vec![discard],
                    ..free()
                };
                x.g.dev(mtg_engine::DevOp::Life {
                    player: D,
                    life: 14,
                })
                .unwrap();
                assert!(x
                    .g
                    .clone()
                    .submit(
                        A,
                        Action::Activate {
                            source: id,
                            index: 0,
                            choices: cost.clone()
                        }
                    )
                    .is_err());
                x.g.dev(mtg_engine::DevOp::Life {
                    player: D,
                    life: 13,
                })
                .unwrap();
                x.activate(id, cost);
                assert!(x.kw(id, Keyword::Deathtouch));
                assert_eq!(x.stats(id), (4, 4));
                x.phase(A, Step::End);
                assert_eq!(x.g.player(B).life, if c == 3 { 18 } else { 19 });
                assert_eq!(x.g.player(A).life, if c == 2 { 23 } else { 19 });
                match c {
                    0 => assert_eq!(x.token(A, "Knight").len(), 1),
                    1 => assert_eq!(x.deck(A), deck - 1),
                    2 => assert!(x.kw(id, Keyword::Lifelink)),
                    3 => assert_eq!(x.g.player(D).life, 11),
                    _ => {
                        assert_eq!(x.stats(id), (5, 5));
                        x.next();
                        x.attack(&[id]);
                        assert!(!x.g.can_block(foe, id));
                        assert!(x.g.can_block(x.foe(BALOTH), id));
                    }
                }
            }
            t.phase(A, Step::End);
            for p in [A, B, C, D] {
                assert_eq!(t.g.player(p).life, life.0 - 1);
            }
        }
        // The Disciple of Nissa
        77 => {
            t.next();
            t.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
            credit(&mut t);
            t.run(Action::DeclareAttackers {
                attackers: vec![(id, P(B))],
            });
            assert_eq!(t.token(A, "Nissa").len(), 2);
            for nissa in ["Nissa, Worldwaker", "Nissa, Sage Animist"] {
                let x = t.own(nissa);
                assert_eq!(t.g.obj(x).def.loyalty, Some(3));
                assert_eq!(
                    t.g.obj(x)
                        .counters
                        .get(&mtg_engine::card::CounterKind::loyalty()),
                    Some(&4)
                );
            }
        }
        // The Disciple of Vess
        78 => {
            t.next();
            t.attack(&[id]);
            t.own("Garruk Wildspeaker");
        }
        // The Keeper of the Yellow Hat
        81 => {
            let hat = t.own("Yellow Hat");
            t.activate(hat, one(O(bear)));
            assert_eq!(t.stats(bear), (6, 6));
            assert!(t.kw(bear, Keyword::Lifelink));
        }
        // Arboria
        3 => {
            t.phase(B, Step::Main1);
            assert!(t.g.can_attack(foe, P(A)));
            assert!(!t.g.can_attack(foe, P(C)));
            t.phase(A, Step::Main1);
            assert!(!t.g.can_attack(bear, P(B)));
            t.land("Island");
            t.phase(B, Step::Main1);
            assert!(t.g.can_attack(foe, P(A)));
            t.next();
            t.phase(B, Step::Main1);
            assert!(!t.g.can_attack(foe, P(A)));
        }
        // Brass Infiniscope
        10 => {
            let mana =
                t.g.legal_mana_actions(A, &|x| x == id)
                    .into_iter()
                    .next()
                    .unwrap();
            let amount = t.g.player(A).pool.total();
            t.run(mana);
            assert_eq!(t.g.player(A).pool.total(), amount + 2);
            t.cast(SHOCK, one(P(B)));
            assert_eq!(t.deck(A), deck);
            for x in [5, 2] {
                t.cast("Shivan Devastator", Choices { x, ..free() });
                assert_eq!(t.life().0, life.0 + 2);
                assert_eq!(t.deck(A), deck - 1);
            }
        }
        // Geometric Weird
        34 => {
            for (x, target) in [
                (SHOCK, P(B)),
                ("Lightning Bolt", P(C)),
                ("Giant Growth", O(bear)),
            ] {
                t.until(|g| g.pending().player() == Some(A));
                t.play(Action::cast(t.card(x), vec![target]));
            }
            assert_eq!(t.g.stack.len(), 3);
            t.settle();
            t.phase(A, Step::End);
            assert_eq!(t.stats(id), (3, 3));
        }
        // Herald of Vengeance
        38 => {
            assert!(t.kw(id, Keyword::Flying));
            for p in [B, C, D] {
                assert!(t.board(p, BEAR).is_empty());
                assert_eq!(t.board(p, BALOTH).len(), 1);
            }
            assert!(t.g.is_on_battlefield(bear));
        }
        // The Magic Bandit
        82 => {
            t.next();
            t.attack(&[id]);
            t.post();
            let card = t.find(B, SHOCK, Exile);
            credit(&mut t);
            let a=t.legal(card).into_iter().find(|a|matches!(a,Action::Cast{choices,..} if choices.targets.contains(&vec![P(B)]))).expect("permission to cast");
            t.run(a);
            assert_eq!(t.life().1, life.1 - 7);
            let mut own = t.clone();
            own.land("Island");
            assert_eq!(own.board(A, "Island").len(), 1);
            t.next();
            t.attack(&[id]);
            t.post();
            let land =
                t.g.player(B)
                    .exile
                    .iter()
                    .copied()
                    .find(|&x| {
                        t.name(x) == "Plains"
                            && t.g
                                .clone()
                                .submit(
                                    A,
                                    Action::PlayLand {
                                        card: x,
                                        back: false,
                                    },
                                )
                                .is_ok()
                    })
                    .expect("permission to play a land");
            t.run(Action::PlayLand {
                card: land,
                back: false,
            });
            let result = t.board(A, "Plains");
            assert_eq!(result.len(), 2);
            assert_eq!(result.iter().filter(|&&x| t.g.obj(x).token).count(), 1);
        }
        // War of the Spark
        91 => {
            assert_eq!(t.ki(id), 1);
            for p in [A, B, C, D] {
                t.find(p, "Walking Corpse", Hand);
                if p != D {
                    t.find(p, "Shriekdiver", Battlefield);
                }
            }
            let bolas = t.find(D, "Nicol Bolas, Dragon-God", Battlefield);
            let before = [A, B, C, D].map(|p| t.g.permanents_of(p).len());
            t.until(|g| {
                matches!(
                    g.pending(),
                    Decision::PickCards {
                        player: A,
                        purpose: mtg_engine::decision::Purpose::Sacrifice,
                        min: 0,
                        max: 5,
                        ..
                    }
                )
            });
            let mut zero = t.clone();
            zero.run(Action::PickCards { cards: vec![] });
            assert_eq!(before, [A, B, C, D].map(|p| zero.g.permanents_of(p).len()));
            t.prefer = BEAR;
            t.run(Action::PickCards {
                cards: vec![bear, t.own(DRAKE)],
            });
            assert_eq!(
                before.map(|a| a - 2),
                [A, B, C, D].map(|p| t.g.permanents_of(p).len())
            );
            assert!(t.g.is_on_battlefield(bolas));
            let c = t.own(BALOTH);
            t.g.dev(mtg_engine::DevOp::Counters {
                card: c,
                kind: mtg_engine::card::CounterKind::P1P1,
                delta: 1,
            })
            .unwrap();
            t.aim = O(bolas);
            t.until(|g| {
                matches!(
                    g.pending(),
                    Decision::PickTargets {
                        purpose: mtg_engine::decision::Purpose::Proliferate,
                        ..
                    }
                )
            });
            t.aim = O(c);
            t.settle();
            assert_eq!(t.ki(c), 4);
            moved(&t.g, bolas, Exile);
            moved(&t.g, id, Graveyard);
        }
        // Andrios, Roaming Explorer
        1 => {
            assert!(t.kw(id, Keyword::Reach));
            t.next();
            let mana =
                t.g.legal_mana_actions(A, &|x| x == id)
                    .into_iter()
                    .next()
                    .unwrap();
            t.run(mana);
            assert_eq!(t.g.player(A).pool.counts(), [1, 1, 1, 1, 1, 0]);
            let cast = t.put_on_stack(t.card(BEAR), free());
            assert_eq!(t.g.obj(cast).def.pt, Some((4, 3)));
            t.settle();
            let paid = moved(&t.g, cast, Battlefield);
            assert_eq!(t.stats(paid), (4, 3));
            assert_eq!(t.stats(bear), (2, 2));
            t.next();
            let mut alone = t.clone();
            alone.attack(&[paid]);
            assert_eq!(alone.stats(paid), (4, 3));
            let mut idle = t.clone();
            idle.attack(&[id]);
            assert_eq!(idle.stats(paid), (4, 3));
            t.attack(&[id, paid, bear]);
            assert_eq!(t.stats(paid), (16, 9));
            assert_eq!(t.stats(bear), (2, 2));
            t.phase(A, Step::Main2);
            assert_eq!(t.stats(paid), (4, 3));
        }
        // Champions of Archery
        15 => {
            assert!(t.kw(id, Keyword::Reach));
            assert_eq!(t.stats(t.own("Isamaru, Hound of Konda")), (3, 2));
        }
        // Frogkin Kidnapper
        31 => {
            let held = t.find(B, SHOCK, Exile);
            t.phase(B, Step::Main1);
            t.g.dev(mtg_engine::DevOp::Mana {
                player: B,
                colors: vec![5],
                amount: 3,
            })
            .unwrap();
            let a =
                t.g.legal_actions_of_card(B, held)
                    .into_iter()
                    .find(|a| matches!(a, Action::Activate { .. }))
                    .unwrap();
            t.run(a);
            moved(&t.g, held, Hand);
        }
        // Phyrexian Adapter
        59 => {
            let x = t.token(A, "Incubator")[0];
            for name in ["Food", "Blood", "Clue", "Treasure", "Powerstone"] {
                assert!(t.g.characteristics(x).types.has_subtype(name));
            }
            let mut food = t.clone();
            food.act(x, 1, free());
            assert_eq!(food.life().0, life.0 + 3);
            t.activate(x, free());
            assert!(!t.g.characteristics(x).types.has_subtype("Food"));
        }
        // Roalesk, Prime Specimen
        66 => {
            assert!(t.kw(id, Keyword::Flying));
            t.next();
            t.attack(&[id]);
            assert!(!t.g.can_block(foe, id));
        }
        // The Keeper of Dark Pacts
        80 => {
            t.next();
            assert_eq!(t.life().0, life.0 - 1);
            assert_eq!(t.deck(A), deck - 2);
            t.g.dev(mtg_engine::DevOp::Move {
                card: id,
                zone: Hand,
                bottom: false,
            })
            .unwrap();
            credit(&mut t);
            t.cast(n, free());
            t.next();
            assert_eq!(t.life().0, life.0 - 3);
            assert_eq!(t.deck(A), deck - 5);
        }
        // The Battle of Dragon Brothers
        74 => {
            assert_eq!(t.ki(id), 6);
            assert!(t.board(A, BEAR).is_empty() && t.board(B, BEAR).is_empty());
            t.g.dev(mtg_engine::DevOp::Counters {
                card: id,
                kind: mtg_engine::card::CounterKind::Named("DEFENSE".into()),
                delta: -6,
            })
            .unwrap();
            t.settle();
            assert_eq!(t.hand(B), 0);
            assert_eq!(t.deck(A), deck - 7);
            let back = t.own("Fate Reforged");
            assert!(t.g.shows_back(back));
            t.next();
            assert_eq!(t.token(A, "Elder").len(), 1);
            t.next();
            assert_eq!(t.ki(t.own(n)), 6);
        }
        // Underdark Beholder
        88 => {
            assert_eq!(t.ki(id), 10);
            let mut branch = t.clone();
            branch.cast(SHOCK, one(O(id)));
            assert_eq!(branch.ki(id), 8);
            assert_eq!(branch.hit(id), 0);
            let mut fail = t.clone();
            fail.g
                .dev(mtg_engine::DevOp::Counters {
                    card: id,
                    kind: mtg_engine::card::CounterKind::Named("EYESTALK".into()),
                    delta: -9,
                })
                .unwrap();
            fail.cast(SHOCK, one(O(id)));
            moved(&fail.g, id, Graveyard);
            t.next();
            let before = t.deck(A);
            t.attack(&[id]);
            assert_eq!(t.deck(A), before - 1);
        }
        // The Rebellious Intelligence
        85 => {
            let mut open = t.clone();
            open.next();
            open.card("Hill Giant");
            assert_eq!(open.g.player(A).sideboard.len(), 1);
            t.g.set_commander_sealed(true);
            t.next();
            t.card("Savannah Lions");
            assert!(t.g.player(A).sideboard.is_empty());
            let mana =
                t.g.legal_mana_actions(A, &|x| x == id)
                    .into_iter()
                    .next()
                    .unwrap();
            t.run(mana);
            assert_eq!(t.g.player(A).pool.total(), 5);
        }
        // Wizened Arbiter
        93 => {
            t.card("Savannah Lions");
            assert_eq!(t.hand(A), 3);
            assert_eq!(t.g.player(A).sideboard.len(), 1);
        }
        // Tornellan Protector
        87 => {
            t.next();
            credit(&mut t);
            t.activate(id, one(P(A)));
            for spell in ["Lava Axe", "Volcanic Hammer"] {
                let before = t.life().0;
                t.cast(spell, one(P(A)));
                let delta = before - t.life().0;
                let prevention = (if spell == "Lava Axe" { 5 } else { 3 }) - delta;
                assert!((1..=3).contains(&prevention));
            }
        }
        // Power Struggle
        61 => {
            let old =
                t.g.battlefield
                    .iter()
                    .copied()
                    .map(|x| (x, t.g.obj(x).controller))
                    .collect::<Vec<_>>();
            t.phase(B, Step::Main1);
            let swapped = old
                .iter()
                .filter(|(x, p)| t.g.obj(*x).controller != *p)
                .collect::<Vec<_>>();
            assert_eq!(swapped.len(), 2);
            assert!(swapped.iter().any(|(_, p)| *p == B));
        }
        // Xyru Specter
        95 => {
            t.next();
            t.attack(&[id]);
            t.post();
            assert_eq!(t.hand(B), 3);
        }
        // Lydari Druid
        46 => {
            assert!([A, B, C, D].iter().any(|&p| !t
                .g
                .characteristics(t.find(p, "Forest", Battlefield))
                .types
                .has_subtype("Forest")));
        }
        // Discord, Lord of Disharmony
        20 => {
            t.phase(A, Step::End);
            let ticket = t.g.table_spell_offers(A)[0];
            assert_eq!(t.name(ticket), "Savannah Lions");
            assert!(t.legal(ticket).is_empty());
            assert!(t.g.player(A).exile.is_empty());
            assert!(t.g.table_spell_offers(B).is_empty());
            t.next();
            let mut expired = t.clone();
            expired.phase(A, Step::End);
            assert_eq!(expired.g.obj(ticket).zone, Gone);
            assert!(expired.legal(ticket).is_empty());
            t.g.dev(mtg_engine::DevOp::Mana {
                player: A,
                colors: vec![5],
                amount: 1,
            })
            .unwrap();
            let action = t
                .legal(ticket)
                .into_iter()
                .find(|x| matches!(x, Action::Cast { .. }))
                .expect("named spell");
            let mut removed = t.clone();
            removed
                .g
                .dev(mtg_engine::DevOp::Move {
                    card: id,
                    zone: Graveyard,
                    bottom: false,
                })
                .unwrap();
            removed.settle();
            removed.run(action.clone());
            assert!(removed.g.table_spell_offers(A).is_empty());
            assert!(removed.g.obj(removed.own("Savannah Lions")).token);
            t.run(action);
            assert!(t.g.obj(t.own("Savannah Lions")).token);
            assert_eq!(t.g.table_spell_offers(A).len(), 1);
            assert_ne!(t.g.table_spell_offers(A)[0], ticket);
            assert_eq!(t.g.player(A).pool.total(), 0);
        }
        // Aswan Jaguar
        5 => {
            t.next();
            credit(&mut t);
            let a = t
                .legal(id)
                .into_iter()
                .find(|x| matches!(x, Action::Activate { .. }))
                .expect("chosen subtype");
            let victim = if let Action::Activate { ref choices, .. } = a {
                let O(v) = choices.targets[0][0] else {
                    panic!()
                };
                v
            } else {
                panic!()
            };
            t.run(a);
            moved(&t.g, victim, Graveyard);
        }
        // Goblin Polka Band
        36 => {
            t.next();
            credit(&mut t);
            let before =
                t.g.battlefield
                    .iter()
                    .filter(|&&x| t.g.obj(x).tapped)
                    .count();
            t.activate(
                id,
                Choices {
                    x: 3,
                    targets: vec![vec![]],
                    ..free()
                },
            );
            let tapped =
                t.g.battlefield
                    .iter()
                    .filter(|&&x| t.g.obj(x).tapped)
                    .count();
            assert_eq!(tapped, before + 4);
        }
        // Pandora's Box
        55 => {
            let before = t.g.battlefield.len();
            t.activate(id, free());
            assert!(t.g.battlefield.len() > before);
        }
        // Big Spender
        7 => {
            assert!(t.kw(id, Keyword::Haste));
            let mut combat = t.clone();
            combat.blocked(bear, foe);
            assert_eq!(combat.token(A, "Treasure").len(), 1);
            let pay = vec![t.own(MEM), t.own(RING)];
            t.activate(
                id,
                Choices {
                    sacrifice: pay.clone(),
                    ..free()
                },
            );
            for x in pay {
                moved(&t.g, x, Graveyard);
            }
            check_book(&t, book, Hand);
        }
        // Celestial Vault
        14 => {
            t.activate(id, free());
            let hidden = check_book(&t, book, Exile);
            assert_eq!(t.hand(A), 3);
            t.act(id, 1, free());
            moved(&t.g, id, Graveyard);
            assert_eq!(moved(&t.g, hidden, Hand), check_book(&t, book, Hand));
        }
        // Daxiver, Izzet Electromancer, Paradigm Shifter
        19 | 56 => {
            if i == 56 {
                check_book(&t, book, Hand);
            }
            t.next();
            let mana =
                t.g.legal_mana_actions(A, &|x| x == id)
                    .into_iter()
                    .next()
                    .unwrap();
            t.run(mana);
            assert!(t.g.obj(id).tapped);
            assert_eq!(t.g.player(A).pool.total(), if i == 19 { 1 } else { 2 });
        }
        // Drake Stone
        22 => {
            assert_eq!(t.ki(id), 4);
            let mut bottom = t.clone();
            bottom.act(id, 1, one(O(foe)));
            assert_eq!(bottom.ki(id), 1);
            assert_eq!(
                bottom.g.player(B).library.first(),
                Some(&moved(&bottom.g, foe, Library))
            );
            let mut steal = t.clone();
            steal
                .g
                .dev(mtg_engine::DevOp::Counters {
                    card: id,
                    kind: mtg_engine::card::CounterKind::loyalty(),
                    delta: 3,
                })
                .unwrap();
            steal.act(id, 2, Choices::targets(vec![vec![O(foe), O(ring)]]));
            for x in [foe, ring] {
                assert_eq!(steal.g.obj(x).controller, A);
            }
            t.activate(id, free());
            assert_eq!(t.ki(id), 5);
            assert_eq!(t.deck(A), deck - 1);
            assert_eq!(t.hand(A), 3);
            for p in [B, C, D] {
                assert_eq!(t.hand(p), 2);
            }
        }
        // Experimental Pilot
        27 => {
            let a = t.card(SHOCK);
            let b = t.card(BEAR);
            t.activate(
                id,
                Choices {
                    discard: vec![a, b],
                    ..free()
                },
            );
            check_book(&t, book, Hand);
            assert_eq!(t.hand(A), 2);
            let car = t.own("Renegade Freighter");
            t.activate(
                car,
                Choices {
                    tap: vec![id],
                    ..free()
                },
            );
            assert!(t.g.obj(id).tapped);
        }
        // Goblin Bruiser, Titanic Pelagosaur
        35 | 86 => {
            let power = if i == 35 { 3 } else { 4 };
            assert_eq!(t.stats(id), (power, if i == 35 { 3 } else { 6 }));
            assert!(t.legal(id).is_empty());
            t.next();
            t.attack(&[id]);
            t.post();
            assert_eq!(t.life().1, life.1 - power);
        }
        // Ishkanah, Broodmother
        41 => {
            assert!(t.kw(id, Keyword::Reach));
            assert_eq!(t.stats(id), (3, 5));
            assert_eq!(t.stats(t.own("Giant Spider")), (3, 6));
            assert_eq!(t.stats(t.foe("Giant Spider")), (2, 4));
            let gy = t.g.player(A).graveyard.clone();
            t.activate(
                id,
                Choices {
                    cost_picks: vec![gy],
                    ..free()
                },
            );
            check_book(&t, book, Hand);
            assert_eq!(t.g.player(A).exile.len(), 2);
        }
        // Joven and Chandler
        42 => {
            t.next();
            credit(&mut t);
            t.g.dev(mtg_engine::DevOp::Tap {
                card: ring,
                tapped: true,
            })
            .unwrap();
            t.activate(id, one(O(ring)));
            assert_eq!(t.g.obj(ring).controller, A);
            assert!(!t.g.obj(ring).tapped);
            assert!(t.kw(ring, Keyword::Haste));
            t.phase(B, Step::Main1);
            assert_eq!(t.g.obj(ring).controller, B);
            t.g.dev(mtg_engine::DevOp::Move {
                card: ring,
                zone: Graveyard,
                bottom: false,
            })
            .unwrap();
            t.settle();
            assert_eq!(t.stats(id), (4, 4));
        }
        // Ogre Painbringer
        50 => {
            for p in [A, B, C, D] {
                assert_eq!(t.g.player(p).life, life.0 - 3);
            }
        }
        // P-Joven and Chandler
        54 => {
            assert_eq!(t.stats(bear), (4, 4));
            assert!(t.kw(bear, Keyword::Haste));
            assert!(t.kw(id, Keyword::Haste));
            t.aim = O(ring);
            t.attack(&[bear]);
            t.post();
            moved(&t.g, ring, Graveyard);
        }
        // Phila, Unsealed
        58 => {
            t.g.dev(mtg_engine::DevOp::Put {
                owner: A,
                def: db.get("Ichor Rats").unwrap(),
                zone: Hand,
                count: 1,
                ready: true,
                bottom: false,
            })
            .unwrap();
            t.cast("Ichor Rats", free());
            assert_eq!(t.g.poison(A), 0);
            for p in [B, C, D] {
                assert_eq!(t.g.poison(p), 1);
            }
            t.activate(id, one(O(ring)));
            moved(&t.g, ring, Exile);
        }
        // The Covert Blue Mage
        76 => {
            let eq = t.own("Covert Sunglasses");
            assert!(t.g.obj(eq).token);
            t.activate(eq, one(O(bear)));
            t.attack(&[bear]);
            assert!(!t.g.can_block(foe, bear));
        }
        // Valko Indorian, Researcher
        89 => {
            t.g.dev(mtg_engine::DevOp::Put {
                owner: A,
                def: db.get(RING).unwrap(),
                zone: Hand,
                count: 1,
                ready: true,
                bottom: false,
            })
            .unwrap();
            t.cast(RING, free());
            assert_eq!(t.stats(id), (3, 3));
        }
        _ => panic!("unverified {n}"),
    }
}
