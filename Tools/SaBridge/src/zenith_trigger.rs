use super::*;
#[path = "../tests/support/sticker211.rs"]
mod sticker211;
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
    fn challenge_menace(&mut self, attacker: ObjectId) {
        self.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
        let one = self.field(B, "Rumbling Baloth");
        let two = self.field(B, "Wind Drake");
        let block = |ids: Vec<ObjectId>| Action::DeclareBlockers {
            blocks: ids.into_iter().map(|id| (id, attacker)).collect(),
        };
        assert!(self.g.clone().submit(B, block(vec![one])).is_err());
        assert!(self.g.clone().submit(B, block(vec![one, two])).is_ok());
        assert!(self.g.clone().submit(B, block(vec![])).is_ok());
    }
    fn oppose(&mut self, ids: &[ObjectId]) {
        self.until(|g| g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. }));
        self.run(Action::DeclareAttackers {
            attackers: ids.iter().map(|&id| (id, Target::Player(A))).collect(),
        });
    }
    fn sight(&self, surveil: bool, looked: u32) {
        let counted: Vec<_> = self
            .events
            .iter()
            .filter_map(|e| match e {
                Event::Scried {
                    player: A,
                    surveil,
                    looked,
                    ..
                } => Some((*surveil, *looked)),
                _ => None,
            })
            .collect();
        assert_eq!(counted, vec![(surveil, looked)]);
    }
    fn flash_window(&mut self, id: ObjectId) {
        self.phase(B, Step::Main1);
        self.submit(Action::Pass);
        assert_eq!(self.g.pending().player(), Some(A));
        assert!(self.granted(A, id));
    }
    fn prowess(&mut self, id: ObjectId, x: ObjectId, p: i32, d: i32) {
        self.check_pt(id, p, d);
        self.spell(x, Target::Player(B));
        self.check_pt(id, p + 1, d + 1);
        self.phase(B, Step::Main1);
        self.check_pt(id, p, d);
    }

    fn attack_group(&mut self, ids: &[ObjectId]) {
        self.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
        self.run(Action::DeclareAttackers {
            attackers: ids.iter().map(|&id| (id, Target::Player(B))).collect(),
        });
    }
    fn turn_up(&mut self, c: ObjectId) -> ObjectId {
        let a = self.legal(
            c,
            |a| matches!(a,Action::Cast{choices,..}if choices.face_down),
        );
        self.run(a);
        let x = *self.g.battlefield.last().unwrap();
        assert!(self.g.is_face_down(x));
        self.check_pt(x, 2, 2);
        self.activate(x);
        assert!(!self.g.is_face_down(x));
        x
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

fn sticker_four_seats(db: &mut mtg_engine::CardDb, mut data: Value, pt: bool) {
    for _ in 0..2 {
        data["players"].as_array_mut().unwrap().push(json!({
            "life": 40, "library": ["Island","Island"], "battlefield": ["Runeclaw Bear"]
        }));
    }
    let mut t = Trial {
        g: scenario::build(db, &serde_json::from_value(data).unwrap()).unwrap(),
        events: vec![],
        aim: Target::Player(B),
        prefer: "",
        max_targets: false,
    };
    let sheet = mtgb_sa::sticker_sheets().unwrap().into_iter()
        .find(|s| s.name == "Jetpack Death Seltzer").unwrap();
    t.g.set_sticker_sheets(A, vec![sheet]);
    let c = t.g.player(A).hand[0];
    let host = t.field(A, "Runeclaw Bear");
    t.submit(Action::cast(c, vec![]));
    t.until(|g| matches!(g.pending(), Decision::PickOptions {purpose:Purpose::Optional, ..}));
    t.submit(Action::yes(true));
    t.until(|g| matches!(g.pending(), Decision::PickCards {purpose:Purpose::ChooseStickerTarget, ..}));
    let Decision::PickCards {options, ..} = t.g.pending() else { unreachable!() };
    assert!(options.contains(&host) && options.iter().all(|&id| t.g.obj(id).owner == A));
    let sel = practice::Selection { cards: vec![host], ..Default::default() };
    let menu = practice::menu(&t.g, &sel, false).unwrap();
    assert_eq!(menu.message, "选择要贴上贴纸的对象。");
    let action = menu.choices.into_iter().find_map(|c| match c.answer {
        practice::Answer::Submit(a @ Action::PickCards {..}) => Some(a),
        _ => None,
    }).unwrap();
    t.submit(action);
    t.until(|g| matches!(g.pending(), Decision::PickOptions {purpose:Purpose::ChooseSticker, ..}));
    let menu = practice::menu(&t.g, &Default::default(), false).unwrap();
    assert_eq!(menu.message, "选择一张贴纸。");
    assert!(menu.choices.iter().all(|c| c.label.contains("贴纸") && !c.label.contains('[')));
    let wanted = if pt { "力量／防御力贴纸 · 3 张门票 · 2/7" } else { "异能贴纸 · 2 张门票 · 践踏" };
    let pick = menu.choices.into_iter().find(|c| c.label == wanted).unwrap();
    let practice::Answer::Submit(action) = pick.answer else { panic!("sticker action") };
    t.run(action);
    assert_eq!(t.g.stickers_on(host).len(), 1);
    assert_eq!(t.g.tickets_of(A), 0);
    if pt {
        t.check_pt(host, 2, 7);
    } else {
        assert!(t.kw(t.field(A, "Clandestine Chameleon"), "Trample"));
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
    for _ in 0..5 {
        data["players"][0]["battlefield"]
            .as_array_mut()
            .unwrap()
            .extend(
                ["Plains", "Island", "Swamp", "Mountain", "Forest", "Wastes"].map(|x| json!(x)),
            );
    }
    if matches!(n, "Ambassador Blorpityblorpboop" | "Clandestine Chameleon") {
        sticker_four_seats(db, data.clone(), n == "Ambassador Blorpityblorpboop");
    }
    let origin = match n {
        "Flitting Guerrilla"
        | "Hateful Eidolon"
        | "Kraven the Hunter"
        | "Nils, Discipline Enforcer"
        | "Onyx Talisman"
        | "Phytotitan"
        | "Pollywog Symbiote"
        | "Rith, Liberated Primeval"
        | "Satoru, the Infiltrator"
        | "The Ash Lizard"
        | "Unnatural Growth"
        | "Whiplash, Vengeful Engineer"
        | "Baeloth Barrityl, Entertainer"
        | "Mana Web"
        | "Flummoxed Cyclops"
        | "Essence Symbiote"
        | "Purity"
        | "Seraph" => "battlefield",
        "Boneyard Aberration"
        | "Expedition Supplier"
        | "Gixian Recycler"
        | "Kwia Vigorbloom"
        | "Mitotic Ultimus"
        | "Nacatl War-Pride"
        | "Prowling Geistcatcher"
        | "Slimefoot, Thallid Transplant"
        | "Smog Smasher"
        | "Swarm Saboteur"
        | "Tireless Angler"
        | "Xander's Wake"
        | "Kediss, Emberclaw Familiar"
        | "Tomakul Phoenix"
        | "Kevin, Questing Dragon"
        | "Mirror-Shield Hoplite"
        | "Virtual Assistant" => "battlefield",
        "Alex Wilder, Runaway"
        | "Arden Angel"
        | "Vanguard of the Restless"
        | "Vengeful Pharaoh" => "graveyard",
        "\"Ach! Hans, Run!\""
        | "Adrestia"
        | "Amalia Benavides Aguirre"
        | "Aminatou, Veil Piercer"
        | "Ancient Bronze Dragon"
        | "Biowaste Blob"
        | "Bismuth Mindrender"
        | "Bronze Bombshell"
        | "Cabal Therapist"
        | "Chicken Egg"
        | "Cosmic Horror"
        | "Crystal Golem"
        | "Draco"
        | "Dragon's Rage Channeler"
        | "Dwarven Soldier"
        | "East-Mark Cavalier"
        | "Erhnam Djinn"
        | "Erica Ortegas, Plucky Pilot"
        | "Fickle Efreet"
        | "Gauntlet of Might"
        | "Geode Golem"
        | "Geode Rager"
        | "Ghost of Ramirez DePietro"
        | "Goma Fada Vanguard"
        | "Hekma Sentinels"
        | "Hollow Specter"
        | "Impetuous Devils"
        | "Incisor Glider"
        | "Intrepid Outlander"
        | "Invisible Woman, Sue Storm"
        | "Isperia the Inscrutable"
        | "Ixhel, Scion of Atraxa"
        | "Kiyomaro, First to Stand"
        | "Klauth, Unrivaled Ancient"
        | "Lairwatch Giant"
        | "Lone Revenant"
        | "Ma Chao, Western Warrior"
        | "Marisi, Breaker of the Coil"
        | "Neyali, Suns' Vanguard"
        | "Niv-Mizzet, Guildpact"
        | "O-Kagachi, Vengeful Kami"
        | "Ohabi Caleria"
        | "Pack Leader"
        | "Piru, the Volatile"
        | "Rage Extractor"
        | "Rasaad yn Bashir"
        | "Reality Smasher"
        | "Reaper King"
        | "Riveteers Ascendancy"
        | "Royal Decree"
        | "Ruhan of the Fomori"
        | "Shyft"
        | "Snooping Page"
        | "Sosuke, Son of Seshiro"
        | "Starlit Soothsayer"
        | "Su-Chi Cave Guard"
        | "Sunken City"
        | "Szarel, Genesis Shepherd"
        | "Taniwha"
        | "Teferi's Veil"
        | "Tesak, Judith's Hellhound"
        | "Teysa, Envoy of Ghosts"
        | "The Key to the Vault"
        | "Tokka & Rahzar, Terrible Twos"
        | "Tomik, Wielder of Law"
        | "Valley Questcaller"
        | "Velukan Dragon"
        | "Vraska's Conquistador"
        | "W'Kabi, Shield of the Nation"
        | "War's Toll"
        | "We Ride at Dawn"
        | "Wintermoor Commander" => "battlefield",
        "Academy Wall"
        | "Ace, Fearless Rebel"
        | "Adeline, Resplendent Cathar"
        | "Aid from the Cowl"
        | "Alandra, Sky Dreamer"
        | "Alibou, Ancient Witness"
        | "Aligned Heart"
        | "All Will Be One"
        | "Amazing Alliance"
        | "Ambassador K'Ehleyr"
        | "Amphibious Kavu"
        | "Amy Rose"
        | "Ancestral Katana"
        | "Anointer of Valor"
        | "Anthousa, Setessan Hero"
        | "Aphetto Runecaster"
        | "Arbiter of the Ideal"
        | "Archdemon of Unx"
        | "Archfiend of Depravity"
        | "Archon of Sun's Grace"
        | "Archpriest of Shadows"
        | "Arctic Nishoba"
        | "Argentum Armor"
        | "Arius, Flyby Trawler"
        | "Arvad, Weatherlight Smuggler"
        | "Ashcoat of the Shadow Swarm"
        | "Assemble the Legion"
        | "Astral Drift"
        | "Astral Slide"
        | "Aven Farseer"
        | "Ayara's Oathsworn"
        | "Banon, the Returners' Leader"
        | "Baron Strucker, HYDRA Overlord"
        | "Barret Wallace"
        | "Battle Mammoth"
        | "Beastmaster Ascension"
        | "Bellowing Mauler"
        | "Bereavement"
        | "Bess, Soul Nourisher"
        | "Betor, Ancestor's Voice"
        | "Bilbo's Ring"
        | "Biotransference"
        | "Bladegriff Prototype"
        | "Blaring Captain"
        | "Blight Mound"
        | "Blood Funnel"
        | "Bloodchief Ascension"
        | "Bloodcurdler"
        | "Bloodhall Ooze"
        | "Bog-Strider Ash"
        | "Boggart Mob"
        | "Bonethorn Valesk"
        | "Boon of the Spirit Realm"
        | "Boros Strike-Captain"
        | "Breeches, Eager Pillager"
        | "Brimstone Roundup"
        | "Bringer of the Black Dawn"
        | "Bringer of the Blue Dawn"
        | "Bringer of the Green Dawn"
        | "Bringer of the White Dawn"
        | "Brink of Madness"
        | "Bulwark"
        | "Buxton, Decorated Host"
        | "Caldaia Guardian"
        | "Call for Unity"
        | "Casey Jones, Back Alley Brute"
        | "Catacomb Dragon"
        | "Cavern-Hoard Dragon"
        | "Cephalid Vandal"
        | "Cerise, Slayer of Fear"
        | "Chandra's Incinerator"
        | "Chekov and McCoy"
        | "Chief Warg's Company"
        | "Chishiro, the Shattered Blade"
        | "Chlorophant"
        | "Chronozoa"
        | "Cinderheart Giant"
        | "Circu, Dimir Lobotomist"
        | "Clement, the Worrywort"
        | "Cleric of Life's Bond"
        | "Cloudstone Curio"
        | "Coiling Stalker"
        | "Comforting Counsel"
        | "Consul's Lieutenant"
        | "Consuming Blob"
        | "Consuming Oni"
        | "Cosmic Cube"
        | "Countryside Crusher"
        | "Creakwood Liege"
        | "Crossway Troublemakers"
        | "Crown of Gondor"
        | "Crypt Feaster"
        | "Cryptid Inspector"
        | "Curzon Dax, Bound by Blood"
        | "Cutthroat Negotiator"
        | "Cyclops Gladiator"
        | "Dancing Sword"
        | "Daxos's Torment"
        | "Deadly Grub"
        | "Death Match"
        | "Deathbringer Liege"
        | "Descent into Avernus"
        | "Deus of Calamity"
        | "Dire Fleet Warmonger"
        | "Dire Undercurrents"
        | "Director Nick Fury"
        | "Diregraf Colossus"
        | "Doc Ock's Tentacles"
        | "Dokuchi Silencer"
        | "Dragonborn Champion"
        | "Dragonfly Swarm"
        | "Drannith Healer"
        | "Drannith Stinger"
        | "Dreadhorde Invasion"
        | "Dreamshaper Shaman"
        | "Dredger's Insight"
        | "Dromar, the Banisher"
        | "Drumbellower"
        | "Dunerider Outlaw"
        | "Durnan of the Yawning Portal"
        | "Duskmantle Seer"
        | "Dystopia"
        | "Dáin of the Ancient Halls"
        | "Edea, Possessed Sorceress"
        | "Edward Kenway"
        | "Elder Brain"
        | "Elderfang Venom"
        | "Electropotence"
        | "Elemental Mascot"
        | "Elkin Lair"
        | "Endless Foot Assault"
        | "Enigmatic Incarnation"
        | "Enormous Energy Blade"
        | "Eriette of the Charmed Apple"
        | "Eris, Roar of the Storm"
        | "Estinien Varlineau"
        | "Exhibition Tidecaller"
        | "Exsanguinator Cavalry"
        | "Exuberant Wolfbear"
        | "Ezekiel Sims, Spider-Totem"
        | "Faramir, Steward of Gondor"
        | "Fathom Fleet Captain"
        | "Fecund Greenshell"
        | "Feline Sovereign"
        | "Felisa, Fang of Silverquill"
        | "Fey Steed"
        | "Fiendlash"
        | "Finneas, Ace Archer"
        | "Firemane Commando"
        | "Fleeting Aven"
        | "Flickering Hound"
        | "Flourishing Fox"
        | "Forlorn Pseudamma"
        | "Froghemoth"
        | "Furnace Punisher"
        | "Gadrak, the Crown-Scourge"
        | "Gagh Slinger"
        | "Galion, Elvenking's Butler"
        | "Gallia of the Endless Dance"
        | "Galvanoth"
        | "Gandalf the Grey"
        | "Gargos, Vicious Watcher"
        | "Garruk's Harbinger"
        | "Gate to the Aether"
        | "Genemorph Imago"
        | "Gev, Scaled Scorch"
        | "Ghyrson Starn, Kelermorph"
        | "Girder Goons"
        | "Glamdring"
        | "Glimmer Seeker"
        | "Gnoll Hunter"
        | "Goblin Rabblemaster"
        | "Golden-Tail Trainer"
        | "Goreclaw, Terror of Qal Sisma"
        | "Gorma, the Gullet"
        | "Gray and Adira, Forever Joined"
        | "Great Unclean One"
        | "Guardian of Tazeem"
        | "Guild Feud"
        | "Guiltfeeder"
        | "Gut, True Soul Zealot"
        | "Halana, Kessig Ranger"
        | "Haliya, Guided by Light"
        | "Hallowed Haunting"
        | "Harbin, Vanguard Aviator"
        | "Harness the Storm"
        | "Havi, the All-Father"
        | "Hazardroot Herbalist"
        | "Headless Specter"
        | "Heidegger, Shinra Executive"
        | "Helm of the Host"
        | "Herald of Ilharg"
        | "Hercules, Olympian Hero"
        | "Hermes, Overseer of Elpis"
        | "Hexhaven Invigorator"
        | "Hexplate Wallbreaker"
        | "Hidden Ancients"
        | "Hidden Gibbons"
        | "Hobgoblin Captain"
        | "Hook Horror"
        | "Hordewing Skaab"
        | "Icewrought Sentry"
        | "Ilharg, the Raze-Boar"
        | "Imotekh the Stormlord"
        | "Impetuous Protege"
        | "Impostor Syndrome"
        | "Incursion Specialist"
        | "Industrial Advancement"
        | "Ingenious Infiltrator"
        | "Ink-Treader Nephilim"
        | "Innovative Metatect"
        | "Intruder Alarm"
        | "Invigorating Boon"
        | "Jackal, Genius Geneticist"
        | "Jackknight"
        | "Jeskai Ascendancy"
        | "Jeskai Elder"
        | "Jugan, the Rising Star"
        | "Jurati, Cordial Queen"
        | "Justice"
        | "Kagha, Shadow Archdruid"
        | "Kaima, the Fractured Calm"
        | "Kain, Traitorous Dragoon"
        | "Kambal, Profiteering Mayor"
        | "Kami of Celebration"
        | "Kangee's Lieutenant"
        | "Karlach, Fury of Avernus"
        | "Karona, False God"
        | "Kavu Monarch"
        | "Kestia, the Cultivator"
        | "Kheru Mind-Eater"
        | "Kingpin, Wilson Fisk"
        | "Kinzu of the Bleak Coven"
        | "Kirri, Talented Sprout"
        | "Kitesail Skirmisher"
        | "Knightfisher"
        | "Koll, the Forgemaster"
        | "Koma, World-Eater"
        | "Korvold, Gleeful Glutton"
        | "Kotori, Pilot Prodigy"
        | "Kozilek's Unsealing"
        | "Kragma Warcaller"
        | "Legion Warboss"
        | "Legion of Clay"
        | "Ley Line"
        | "Liberator, Urza's Battlethopter"
        | "Lichenthrope"
        | "Liesa, Forgotten Archangel"
        | "Lifeline"
        | "Light-Paws, Emperor's Voice"
        | "Lightning Rift"
        | "Living Brain, Mechanical Marvel"
        | "Loafing Giant"
        | "Locke, Treasure Hunter"
        | "Loki, God of Mischief"
        | "Lorehold, the Historian"
        | "Lorthos, the Tidemaker"
        | "Losheel, Clockwork Scholar"
        | "Lost Monarch of Ifnir"
        | "Love on the Battlefield"
        | "Lozhan, Dragons' Legacy"
        | "Ludevic, Necro-Alchemist"
        | "Lulu, Loyal Hollyphant"
        | "Luminous Broodmoth"
        | "Lurking Skirge"
        | "Luxurious Locomotive"
        | "Magmablood Archaic"
        | "Magnus the Red"
        | "Magus of the Abyss"
        | "Malignant Growth"
        | "Manor Guardian"
        | "Maralen of the Mornsong"
        | "Marauding Raptor"
        | "Martyr's Bond"
        | "Mask of the Schemer"
        | "Mass of Mysteries"
        | "Meanders Guide"
        | "Merchant Raiders"
        | "Merry, Esquire of Rohan"
        | "Mindstorm Crown"
        | "Minn, Wily Illusionist"
        | "Miriam, Herd Whisperer"
        | "Mirko Vosk, Mind Drinker"
        | "Mirror of Life Trapping"
        | "Mishra's War Machine"
        | "Mole Man, Moloid Master"
        | "Momentum Rumbler"
        | "Momir Vig, Simic Visionary"
        | "Moon-Circuit Hacker"
        | "Moorland Rescuer"
        | "Mornsong Aria"
        | "Mr. Foxglove"
        | "Ms. Bumbleflower"
        | "Mudbutton Cursetosser"
        | "Murasa Ranger"
        | "Murder of Crows"
        | "Muse Seeker"
        | "Mythweaver Poq"
        | "Nadier, Agent of the Duskenel"
        | "Namor the Sub-Mariner"
        | "Namor, Atlantean King"
        | "Neheb, Dreadhorde Champion"
        | "Neheb, the Worthy"
        | "Neyam Shai Murad"
        | "Nick Valentine, Private Eye"
        | "Nikara, Lair Scavenger"
        | "Nissa, Leyline Tamer"
        | "Nullstone Gargoyle"
        | "Nykthos Paragon"
        | "Offspring's Revenge"
        | "Ogre Slumlord"
        | "Opal Caryatid"
        | "Opal Champion"
        | "Opal Gargoyle"
        | "Orah, Skyclave Hierophant"
        | "Oskar, Rubbish Reclaimer"
        | "Ovika, Enigma Goliath"
        | "Owlbear Cub"
        | "Palantír of Orthanc"
        | "Pandemonium"
        | "Patron of the Nezumi"
        | "Persistent Constrictor"
        | "Phyrexian Tyranny"
        | "Pitiless Vizier"
        | "Prickly Marmoset"
        | "Providence of Night"
        | "Psemilla, Meletian Poet"
        | "Psychomancer"
        | "Puca's Covenant"
        | "Pure Reflection"
        | "Purging Scythe"
        | "Putrefaction"
        | "Putrid Hexhag"
        | "Quakebringer"
        | "Quark, Humble Proprietor"
        | "Quartzwood Crasher"
        | "Quest for the Goblin Lord"
        | "Radioactive Man"
        | "Raffine, Scheming Seer"
        | "Raiders' Spoils"
        | "Rampant Frogantua"
        | "Raphael, Most Attitude"
        | "Raphael, Tag Team Tough"
        | "Rashmi, Eternities Crafter"
        | "Rassilon, the War President"
        | "Ravenous Vampire"
        | "Reckless Detective"
        | "Reg Barclay, Fidgety Fantasist"
        | "Regna, the Redeemer"
        | "Relic Robber"
        | "Renegade Silent"
        | "Reptilian Reflection"
        | "Rev, Tithe Extractor"
        | "Rhino, Barreling Brute"
        | "Rhoda, Geist Avenger"
        | "Riders of the Mark"
        | "Rienne, Angel of Rebirth"
        | "Rinoa, Angel Wing"
        | "Rionya, Fire Dancer"
        | "Ripples of Undeath"
        | "Rite of the Raging Storm"
        | "Rolling Hamsphere"
        | "Romulan Bird-of-Prey"
        | "Rubblebelt Braggart"
        | "Sage-Eye Avengers"
        | "Sally Sparrow"
        | "Sam, Loyal Attendant"
        | "Sandbender Scavengers"
        | "Sandwurm Convergence"
        | "Sanwell, Avenger Ace"
        | "Sarevok, Deathbringer"
        | "Saruman of Many Colors"
        | "Savai Thundermane"
        | "Screeching Silcaw"
        | "Scytheclaw"
        | "Season of the Witch"
        | "Seraphic Greatsword"
        | "Seshiro the Anointed"
        | "Seymour Flux"
        | "Shadow Urchin"
        | "Shadow the Hedgehog"
        | "Shadowfax, Lord of Horses"
        | "Shanid, Sleepers' Scourge"
        | "Shark Shredder, Killer Clone"
        | "Shirei, Shizo's Caretaker"
        | "Shisato, Whispering Hunter"
        | "Shoreline Looter"
        | "Shuri, the Black Panther"
        | "Siege Striker"
        | "Sigarda's Aid"
        | "Sigarda, Champion of Light"
        | "Sigil of Valor"
        | "Silas Renn, Seeker Adept"
        | "Simian Sling"
        | "Six"
        | "Skittering Cicada"
        | "Skullbriar, the Walking Grave"
        | "Skullsnatcher"
        | "Smokestack"
        | "Sokenzan Renegade"
        | "Sokka, Swordmaster"
        | "Sokka, Tenacious Tactician"
        | "Somnophore"
        | "Sonic the Hedgehog"
        | "Soul Swallower"
        | "Soulblade Corrupter"
        | "Soultether Golem"
        | "Spawn of Mayhem"
        | "Spectacular Skywhale"
        | "Spider-Man India"
        | "Spider-Man Noir"
        | "Spider-Mobile"
        | "Spiteful Visions"
        | "Stillness in Motion"
        | "Sting, the Glinting Dagger"
        | "Stinkdrinker Bandit"
        | "Stoic Champion"
        | "Stormbeacon Blade"
        | "Street Sweeper"
        | "Sulu, Space Swashbuckler"
        | "Sumala Sentry"
        | "Surly Badgersaur"
        | "Sword of War and Peace"
        | "Sword of the Squeak"
        | "Sylvan Scavenging"
        | "Tackle Artist"
        | "Talion's Messenger"
        | "Tan Jolom, the Worldwalker"
        | "Targ Wrangler"
        | "Tatyova, Steward of Tides"
        | "Tawnos, the Toymaker"
        | "Tectonic Giant"
        | "Tellah, Great Sage"
        | "Terisian Mindbreaker"
        | "Territorial Dispute"
        | "Territorial Gorger"
        | "Tetsuko Umezawa, Pursuer"
        | "Teval's Judgment"
        | "Teval, Arbiter of Virtue"
        | "Teysa, Opulent Oligarch"
        | "The Abyss"
        | "The Balrog of Moria"
        | "The Balrog, Durin's Bane"
        | "The Blue Spirit"
        | "The Destined Warrior"
        | "The Endstone"
        | "The Fantasticar"
        | "The Fifth Doctor"
        | "The Lost and the Damned"
        | "The Magic Mirror"
        | "The Mighty Thor, Jane Foster"
        | "The Mycotyrant"
        | "The Prima Vista"
        | "The Red Terror"
        | "The Serpent Society"
        | "The Weaver King"
        | "Thirsting Axe"
        | "Thoughtbound Primoc"
        | "Thran Vigil"
        | "Throat Slitter"
        | "Thrumming Hivepool"
        | "Thurid, Mare of Destiny"
        | "Tiana, Ship's Caretaker"
        | "Tiger-Tribe Hunter"
        | "Titania, Nature's Force"
        | "Tolarian Entrancer"
        | "Total War"
        | "Tragedy Feaster"
        | "Traxos, Scourge Eternal"
        | "Trepanation Blade"
        | "Triceraton Commander"
        | "Triumph of Cruelty"
        | "Trusted Advisor"
        | "Tymna the Weaver"
        | "Tyranid Harridan"
        | "Uhura, Xenolinguist"
        | "Ultimate Green Goblin"
        | "Undergrowth Champion"
        | "Underworld Breach"
        | "Unlucky Witness"
        | "Unsettled Mariner"
        | "Unstoppable Slasher"
        | "Valkyrie's Call"
        | "Vashta Nerada"
        | "Veiled Apparition"
        | "Veiled Sentry"
        | "Venom, Eddie Brock"
        | "Vesperlark"
        | "Veteran Ice Climber"
        | "Vine Gecko"
        | "Vodalian Tide Mage"
        | "Voracious Tome-Skimmer"
        | "Vorosh, the Hunter"
        | "Vrock"
        | "Vulture, Feathered Fiend"
        | "Vulture, Scheming Scavenger"
        | "Wakka, Devoted Guardian"
        | "Walltop Sentries"
        | "Warrior's Resolve"
        | "Watchful Radstag"
        | "Wave of Rats"
        | "Wheel of Torture"
        | "Wild Mammoth"
        | "Wildwood Mentor"
        | "Wildwood Tracker"
        | "Wilfred Mott"
        | "Wingnut, Bat on the Belfry"
        | "Winota, Joiner of Forces"
        | "Winter, Misanthropic Guide"
        | "Witch-king, Bringer of Ruin"
        | "Witch-king, Sky Scourge"
        | "Wondrous Crucible"
        | "Woodlurker Mimic"
        | "World Queller"
        | "Worldslayer"
        | "Wrangler of the Damned"
        | "Wretched Camel"
        | "Xyris, the Writhing Storm"
        | "Y'shtola, Night's Blessed"
        | "Yuna, Hope of Spira"
        | "Yuriko, the Tiger's Shadow"
        | "Zada, Hedron Grinder"
        | "Zoraline, Cosmos Caller"
        | "Drainpipe Vermin"
        | "Insidious Bookworms"
        | "Guile"
        | "Vigor"
        | "Miara, Thorn of the Glade"
        | "Midnight Entourage" => "battlefield",
        "Benalish Partisan" | "Bladewing's Thrall" | "Bloodghast" | "Deathless Knight"
        | "Gate Colossus" | "Phoenix Chick" => "graveyard",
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
        "Cosmic Horror" | "Piru, the Volatile" | "Sunken City" => {
            data["players"][0]["battlefield"] = json!(["Runeclaw Bear", "Memnite", n])
        }
        "We Ride at Dawn" => data["players"][0]["battlefield"] = json!(["Runeclaw Bear", "Memnite", n]),
        "Chomping Mastasaur" => data["players"][0]["library"] = json!(vec!["Wind Drake"; 25]),
        "Kiyomaro, First to Stand" => data["players"][0]["hand"] = json!(vec!["Island"; 7]),

        "Wumpus Aberration" => {
            data["players"][0]["battlefield"] = json!([
                "Runeclaw Bear",
                "Memnite",
                "Forest",
                "Forest",
                "Forest",
                "Forest"
            ])
        }
        "Reality Smasher" => data["players"][1]["hand"] = json!(["Shock"]),
        "Serra Bestiary" => {
            data["players"][0]["battlefield"] = json!([
                "Runeclaw Bear",
                "Memnite",
                "Plains",
                "Plains",
                "Mountain",
                "Mountain",
                "Mountain"
            ])
        }
        "Draco" => data["players"][0]["battlefield"] = json!(["Runeclaw Bear", "Memnite", n]),
        "Revenant Patriarch" => {
            data["players"][0]["battlefield"] = json!([
                "Runeclaw Bear",
                "Memnite",
                "Swamp",
                "Swamp",
                "Plains",
                "Plains",
                "Plains"
            ])
        }
        _ => {}
    }

    if n == "Bat Colony" {
        data["players"][0]["battlefield"] = json!([
            "Runeclaw Bear",
            "Memnite",
            "Captivating Cave",
            "Promising Vein",
            "Plains"
        ]);
    }
    if n == "Kediss, Emberclaw Familiar" {
        data["players"]
            .as_array_mut()
            .unwrap()
            .push(json!({"life":40,"library":["Forest","Island"]}));
    }
    let g = scenario::build(db, &serde_json::from_value(data).unwrap()).unwrap();
    let mut g = g;
    if matches!(
        n,
        "Boneyard Aberration"
            | "The Ash Lizard"
            | "Expedition Supplier"
            | "Gixian Recycler"
            | "Hangarback Assembler"
            | "Infestation"
            | "Kari Zev, Crew of Two"
            | "Mitotic Ultimus"
            | "Perforator Crocodile"
            | "Slimefoot, Thallid Transplant"
            | "Smog Smasher"
            | "Swarm Saboteur"
            | "Tireless Angler"
            | "Toralf's Disciple"
            | "Xander's Wake"
    ) {
        static LIBRARY: std::sync::OnceLock<std::sync::Arc<mtg_engine::db::CardLibrary>> =
            std::sync::OnceLock::new();
        g.set_card_library(
            LIBRARY
                .get_or_init(|| {
                    std::sync::Arc::new(mtg_engine::db::CardLibrary::new(mtgb_sa::catalog_db(&[])))
                })
                .clone(),
        );
    }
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
        "Abdel Adrian, Gorion's Ward" => {
            t.cast(c);
            assert_eq!(t.g.player(A).exile.len(), 2);
            t.tokens("Soldier", 2);
        }
        "Academy Wall" => {
            hand!("Mountain");
            t.prefer = "Mountain";
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            t.dead(A, "Mountain");
            t.held(A, "Forest");
        }
        "Ace, Fearless Rebel" => {
            t.aim = Target::Object(drake);
            t.attack(c);
            t.dead(A, "Memnite");
            t.check_pt(c, 3, 3);
            t.dead(B, "Wind Drake");
        }
        "Adeline, Resplendent Cathar" => {
            t.hit(bear);
            t.token("Human", 1, 1);
            t.life(40, 37);
        }
        "Aid from the Cowl" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(bot));
            t.phase(A, Step::End);
            assert_eq!(t.count(&t.g.battlefield, "Forest"), 7);
        }
        "Alandra, Sky Dreamer" => {
            let x = hand!("Divination");
            t.cast(x);
            let y = t.token("Drake", 2, 2);
            assert!(t.kw(y, "Flying"));
        }
        "Alibou, Ancient Witness" => {
            t.attack(bot);
            t.life(40, 39);
        }
        "Aligned Heart" => {
            let y = hand!("Memnite");
            let z = hand!("Memnite");
            t.cast(y);
            t.cast(z);
            assert_eq!(t.g.obj(c).counters.values().sum::<i32>(), 1);
            t.token("Monk", 1, 1);
        }
        "Alirios, Enraptured" => {
            t.cast(c);
            let id = t.field(A, n);
            assert!(t.g.obj(id).tapped);
            t.token("Reflection", 3, 2);
        }
        "All Will Be One" => {
            let x = hand!("Travel Preparations");
            t.spell(x, Target::Object(bear));
            t.life(40, 39);
        }
        "Alpine Guide" => {
            add(&mut t, A, Zone::Library, "Mountain");
            t.cast(c);
            assert_eq!(t.count(&t.g.battlefield, "Mountain"), 7);
        }
        "Amazing Alliance" => {
            let x = field!("Isamaru, Hound of Konda");
            t.attack(x);
            t.life(41, 40);
        }
        "Ambassador K'Ehleyr" => {
            add(&mut t, A, Zone::Library, "Shock");
            t.phase(A, Step::BeginCombat);
            t.held(A, "Shock");
            t.held(B, "Forest");
            t.check_pt(c, 3, 3);
        }
        "Amphibious Kavu" => {
            t.attack(c);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            t.run(Action::DeclareBlockers {
                blocks: vec![(drake, c)],
            });
            t.check_pt(c, 5, 5);
        }
        "Amy Rose" => {
            let x = field!("Bonesplitter");
            t.attack(c);
            assert_eq!(t.g.obj(x).attached_to, Some(c));
        }
        "Anathemancer" => {
            add(&mut t, B, Zone::Battlefield, "Command Tower");
            t.cast(c);
            t.life(40, 39);
        }
        "Ancestral Katana" => {
            let x = field!("Goblin Piker");
            t.attack(x);
            assert_eq!(t.g.obj(c).attached_to, Some(x));
            t.check_pt(x, 4, 2);
        }
        "Andromedan Automatons" => {
            add(&mut t, A, Zone::Library, n);
            t.cast(c);
            t.held(A, n);
            t.field(A, n);
        }
        "Angel of Serenity" => {
            t.aim = Target::Object(baloth);
            t.cast(c);
            assert_eq!(t.count(&t.g.player(B).exile, "Rumbling Baloth"), 1);
        }
        "Angelic Sell-Sword" => {
            t.cast(c);
            t.token("Mercenary", 1, 1);
        }
        "Annie Joins Up" => {
            t.aim = Target::Object(baloth);
            t.cast(c);
            t.dead(B, "Rumbling Baloth");
        }
        "Anointer of Valor" => {
            t.attack(bear);
            t.check_pt(bear, 3, 3);
        }
        "Anthousa, Setessan Hero" => {
            let y = t.field(A, "Island");
            t.aim = Target::Object(y);
            let x = hand!("Giant Growth");
            t.spell(x, Target::Object(c));
            t.check_pt(y, 2, 2);
        }
        "Anti-Venom, Horrifying Healer" => {
            t.cast(c);
            t.field(A, "Walking Corpse");
        }
        "Aphetto Runecaster" => {
            let x = hand!("Proteus Machine");
            t.prefer = "Bear";
            t.turn_up(x);
            t.held(A, "Forest");
        }
        "Arahbo, the First Fang" => {
            t.cast(c);
            t.token("Cat", 2, 2);
        }
        "Arbiter of Woe" => {
            let a = t.legal(c, |a| matches!(a, Action::Cast { .. }));
            t.run(a);
            t.life(42, 38);
            t.held(A, "Forest");
            assert_eq!(t.hand(B), 1);
        }
        "Arbiter of the Ideal" => {
            t.hit(c);
            t.phase(A, Step::Upkeep);
            assert_eq!(t.count(&t.g.battlefield, "Forest"), 7);
        }
        "Arboreal Alliance" => {
            t.cast_x(c, 3);
            t.token("Treefolk", 3, 3);
        }
        "Arcbound Overseer" => {
            t.cast(c);
            let id = t.field(A, n);
            t.check_pt(id, 6, 6);
            t.phase(A, Step::Upkeep);
            t.check_pt(id, 7, 7);
        }
        "Archdemon of Unx" => {
            t.prefer = "Memnite";
            t.phase(A, Step::Upkeep);
            t.dead(A, "Memnite");
            t.token("Zombie", 2, 2);
        }
        "Archfiend of Depravity" => {
            t.phase(B, Step::End);
            assert_eq!(t.g.player(B).graveyard.len(), 2);
        }
        "Archon of Sun's Grace" => {
            let y = hand!("Pacifism");
            t.spell(y, Target::Object(baloth));
            let x = t.token("Pegasus", 2, 2);
            assert!(t.kw(x, "Flying"));
        }
        "Archpriest of Shadows" => {
            t.hit(c);
            t.field(A, "Walking Corpse");
        }
        "Arctic Nishoba" => {
            let kill = hand!("Murder");
            t.phase(A, Step::Upkeep);
            t.spell(kill, Target::Object(c));
            t.life(42, 40);
        }
        "Arena of the Ancients" => {
            let x = field!("Isamaru, Hound of Konda");
            t.cast(c);
            assert!(t.g.obj(x).tapped && !t.g.obj(bear).tapped);
        }
        "Argentum Armor" => {
            t.equip(c, bear);
            t.aim = Target::Object(baloth);
            t.attack(bear);
            t.dead(B, "Rumbling Baloth");
        }
        "Arius, Flyby Trawler" => {
            t.attack(c);
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.g.player(A).library.len(), 24);
            t.phase(A, Step::End);
            assert_eq!(t.hand(A), 0);
        }
        "Arvad, Weatherlight Smuggler" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(enemy));
            t.phase(A, Step::End);
            t.check_pt(c, 2, 2);
        }
        "Ashcoat of the Shadow Swarm" => {
            let x = field!("Ravenous Rats");
            t.attack(c);
            t.check_pt(x, 3, 3);
        }
        "Assemble the Legion" => {
            t.phase(A, Step::Upkeep);
            let x = t.token("Soldier", 1, 1);
            assert!(t.kw(x, "Haste"));
            assert_eq!(t.g.obj(c).counters.values().sum::<i32>(), 1);
        }
        "Astral Drift" => {
            let cycle = hand!("Drannith Healer");
            t.aim = Target::Object(bear);
            t.activate(cycle);
            t.held(A, "Forest");
            assert!(!t.g.battlefield.contains(&bear));
            t.phase(A, Step::End);
            t.field(A, "Runeclaw Bear");
        }
        "Astral Slide" => {
            let cycle = hand!("Drannith Healer");
            t.aim = Target::Object(bear);
            t.activate(cycle);
            t.held(A, "Forest");
            assert!(!t.g.battlefield.contains(&bear));
            t.phase(A, Step::End);
            t.field(A, "Runeclaw Bear");
        }
        "Aven Farseer" => {
            let x = hand!("Proteus Machine");
            t.prefer = "Bear";
            t.turn_up(x);
            t.check_pt(c, 2, 2);
        }
        "Ayara's Oathsworn" => {
            t.hit(c);
            t.check_pt(c, 3, 3);
        }
        "Balin, Loremaster" => {
            hand!("Mountain");
            t.cast(c);
            t.dead(A, "Mountain");
            t.held(A, "Forest");
        }
        "Banishment" => {
            t.aim = Target::Object(baloth);
            t.cast(c);
            assert_eq!(t.count(&t.g.player(B).exile, "Rumbling Baloth"), 1);
        }
        "Banon, the Returners' Leader" => {
            hand!("Mountain");
            t.attack(bear);
            t.dead(A, "Mountain");
            t.held(A, "Forest");
        }
        "Baron Strucker, HYDRA Overlord" => {
            hand!("Mountain");
            t.prefer = "Mountain";
            let x = hand!("Doctor Doom");
            t.cast(x);
            t.dead(A, "Mountain");
            t.held(A, "Forest");
        }
        "Barret Wallace" => {
            let x = field!("Bonesplitter");
            t.equip(x, bear);
            t.attack(c);
            t.life(40, 39);
        }
        "Battle Mammoth" => {
            let x = add(&mut t, B, Zone::Hand, "Twiddle");
            t.phase(B, Step::Main1);
            t.spell(x, Target::Object(bear));
            t.held(A, "Forest");
        }
        "Be'lakor, the Dark Master" => {
            t.cast(c);
            t.life(39, 40);
            t.held(A, "Forest");
        }
        "Beastmaster Ascension" => {
            t.attack(bear);
            assert_eq!(t.g.obj(c).counters.values().sum::<i32>(), 1);
        }
        "Bellowing Mauler" => {
            t.phase(A, Step::End);
            assert!(
                (t.g.player(A).life == 36 || t.g.player(A).graveyard.len() == 3)
                    && (t.g.player(B).life == 36 || t.g.player(B).graveyard.len() == 2)
            );
        }
        "Benalish Partisan" => {
            let cycle = hand!("Drannith Healer");
            t.aim = Target::Object(bear);
            t.activate(cycle);
            t.held(A, "Forest");
            let id = t.field(A, n);
            t.check_pt(id, 2, 2);
            assert!(t.g.obj(id).tapped);
        }
        "Bereavement" => {
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(baloth));
            assert_eq!(t.hand(B), 1);
        }
        "Bess, Soul Nourisher" => {
            let x = hand!("Memnite");
            t.cast(x);
            t.check_pt(c, 2, 2);
        }
        "Betor, Ancestor's Voice" => {
            t.aim = Target::Object(bear);
            t.hit(c);
            t.phase(A, Step::End);
            t.check_pt(bear, 5, 5);
        }
        "Bilbo's Ring" => {
            t.equip(c, bear);
            t.attack(bear);
            t.held(A, "Forest");
            t.life(39, 40);
            assert!(!t.g.can_block(baloth, bear));
            assert!(t.g.can_block(baloth, bot));
        }
        "Biotransference" => {
            let x = hand!("Memnite");
            t.cast(x);
            t.life(39, 40);
            t.token("Necron", 2, 2);
        }
        "Bladegriff Prototype" => {
            t.hit(c);
            assert_eq!(t.g.player(B).graveyard.len(), 2);
        }
        "Bladewing's Thrall" => {
            let x = hand!("Shivan Dragon");
            t.cast(x);
            let id = t.field(A, n);
            assert!(t.kw(id, "Flying"));
        }
        "Blaring Captain" => {
            t.attack(c);
            t.check_pt(c, 3, 3);
        }
        "Blight Mound" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(bot));
            t.token("Pest", 1, 1);
            let x = t.army(A)[0];
            t.next();
            t.attack(x);
            t.check_pt(x, 2, 1);
            t.challenge_menace(x);
        }
        "Blood Funnel" => {
            t.prefer = "Memnite";
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            t.dead(A, "Memnite");
            t.life(40, 38);
        }
        "Bloodchief Ascension" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            t.phase(A, Step::End);
            assert_eq!(t.g.obj(c).counters.values().sum::<i32>(), 1);
        }
        "Bloodcurdler" => {
            t.phase(A, Step::Upkeep);
            t.dead(A, "Forest");
            assert_eq!(t.g.player(A).library.len(), 24);
        }
        "Bloodghast" => {
            let x = hand!("Forest");
            t.play(x);
            t.field(A, n);
        }
        "Bloodhall Ooze" => {
            field!("Walking Corpse");
            t.phase(A, Step::Upkeep);
            t.check_pt(c, 3, 3);
        }
        "Bloodhall Priest" => {
            t.cast(c);
            t.life(40, 38);
        }
        "Bog-Strider Ash" => {
            let x = hand!("Goblin Piker");
            t.cast(x);
            t.life(42, 40);
        }
        "Boggart Mob" => {
            t.hit(c);
            t.token("Goblin", 1, 1);
        }
        "Bonethorn Valesk" => {
            let x = hand!("Proteus Machine");
            t.prefer = "Bear";
            t.turn_up(x);
            t.life(40, 39);
        }
        "Boon of the Spirit Realm" => {
            let y = hand!("Pacifism");
            t.spell(y, Target::Object(baloth));
            assert_eq!(t.g.obj(c).counters.values().sum::<i32>(), 1);
        }
        "Boros Strike-Captain" => {
            t.attack_group(&[c, bear, bot]);
            assert_eq!(t.count(&t.g.player(A).exile, "Forest"), 1);
        }
        "Breaching Leviathan" => {
            t.cast(c);
            assert!(t.g.obj(bear).tapped && t.g.obj(baloth).tapped && !t.g.obj(drake).tapped);
        }
        "Breaker of Creation" => {
            let kill = add(&mut t, B, Zone::Hand, "Murder");
            let shock = add(&mut t, B, Zone::Hand, "Shock");
            for _ in 0..3 {
                add(&mut t, B, Zone::Battlefield, "Swamp");
            }
            add(&mut t, B, Zone::Battlefield, "Mountain");
            let friendly = hand!("Murder");
            t.cast(c);
            t.life(77, 40);
            let id = t.field(A, n);
            assert!(t
                .g
                .clone()
                .submit(A, Action::cast(friendly, vec![Target::Object(id)]))
                .is_ok());
            t.phase(B, Step::Main1);
            assert!(t
                .g
                .clone()
                .submit(B, Action::cast(kill, vec![Target::Object(bear)]))
                .is_ok());
            assert!(t
                .g
                .clone()
                .submit(B, Action::cast(kill, vec![Target::Object(id)]))
                .is_err());
            assert_eq!(
                t.g.clone()
                    .submit(B, Action::cast(shock, vec![Target::Object(id)]))
                    .is_ok(),
                false
            );
        }
        "Breeches, Eager Pillager" => {
            t.attack(c);
            t.tokens("Treasure", 1);
        }
        "Brimstone Roundup" => {
            let y = hand!("Memnite");
            let z = hand!("Memnite");
            t.cast(y);
            t.cast(z);
            t.token("Mercenary", 1, 1);
        }
        "Bringer of the Black Dawn" => {
            t.prefer = "Shock";
            t.phase(A, Step::Upkeep);
            t.life(38, 40);
            assert_eq!(
                t.g.obj(*t.g.player(A).library.last().unwrap()).card.name,
                "Shock"
            );
        }
        "Bringer of the Blue Dawn" => {
            t.phase(A, Step::Upkeep);
            t.held(A, "Forest");
            t.held(A, "Wind Drake");
        }
        "Bringer of the Green Dawn" => {
            t.phase(A, Step::Upkeep);
            t.token("Beast", 3, 3);
        }
        "Bringer of the White Dawn" => {
            grave!("Bonesplitter");
            t.phase(A, Step::Upkeep);
            t.field(A, "Bonesplitter");
        }
        "Brink of Madness" => {
            t.phase(A, Step::Upkeep);
            t.dead(A, n);
            assert_eq!(t.hand(B), 0);
        }
        "Bristlebud Farmer" => {
            t.cast(c);
            t.tokens("Food", 2);
        }
        "Bulwark" => {
            for _ in 0..5 {
                hand!("Island");
            }
            t.phase(A, Step::Upkeep);
            t.life(40, 38);
        }
        "Buxton, Decorated Host" => {
            t.hit(bear);
            t.phase(A, Step::End);
            assert_eq!(t.count(&t.g.battlefield, "Memnite"), 3);
        }
        "Caldaia Guardian" => {
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            for x in t.tokens("Citizen", 2) {
                t.check_pt(x, 1, 1);
            }
        }
        "Call for Unity" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(bot));
            t.phase(A, Step::End);
            assert_eq!(t.g.obj(c).counters.values().sum::<i32>(), 1);
            t.check_pt(bear, 3, 3);
        }
        "Cantankerous Keepers" => {
            add(&mut t, A, Zone::Library, "Llanowar Elves");
            t.cast(c);
            t.held(A, "Llanowar Elves");
            assert_eq!(t.g.player(A).graveyard.len(), 5);
        }
        "Captain Kirk, Boldly Going" => {
            t.prefer = "Forest";
            t.cast(c);
            t.held(A, "Forest");
        }
        "Casey Jones, Back Alley Brute" => {
            t.attack(c);
            t.check_pt(c, 5, 3);
            t.life(40, 39);
            t.challenge_menace(c);
        }
        "Catacomb Dragon" => {
            t.attack(c);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            t.run(Action::DeclareBlockers {
                blocks: vec![(drake, c)],
            });
            t.check_pt(drake, 1, 2);
        }
        "Cavern-Hoard Dragon" => {
            t.hit(c);
            t.tokens("Treasure", 1);
        }
        "Celes, Rune Knight" => {
            hand!("Mountain");
            t.cast(c);
            t.dead(A, "Mountain");
            t.held(A, "Forest");
            t.held(A, "Wind Drake");
        }
        "Celestial Mantle" => {
            t.spell(c, Target::Object(bear));
            t.hit(bear);
            t.life(80, 35);
        }
        "Cephalid Vandal" => {
            t.phase(A, Step::Upkeep);
            assert_eq!(t.g.obj(c).counters.values().sum::<i32>(), 1);
            t.dead(A, "Forest");
        }
        "Cerise, Slayer of Fear" => {
            t.hit(c);
            t.held(A, "Wind Drake");
        }
        "Chainsaw" => {
            t.aim = Target::Object(baloth);
            t.cast(c);
            assert_eq!(t.g.obj(baloth).damage, 3);
        }
        "Chainweb Aracnir" => {
            t.aim = Target::Object(drake);
            t.cast(c);
            assert_eq!(t.g.obj(drake).damage, 1);
        }
        "Champions of the Perfect" => {
            let elf = field!("Llanowar Elves");
            let x = hand!("Runeclaw Bear");
            let kill = hand!("Murder");
            let a = t.legal(c, |a| matches!(a, Action::Cast { .. }));
            t.run(a);
            assert!(!t.g.battlefield.contains(&elf));
            assert_eq!(t.count(&t.g.player(A).exile, "Llanowar Elves"), 1);
            t.cast(x);
            t.held(A, "Forest");
            let id = t.field(A, n);
            t.spell(kill, Target::Object(id));
            t.held(A, "Llanowar Elves");
        }
        "Chandra's Incinerator" => {
            t.aim = Target::Object(baloth);
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            assert_eq!(t.g.obj(baloth).damage, 2);
        }
        "Chaos Defiler" => {
            t.prefer = "Wind Drake";
            t.aim = Target::Object(drake);
            t.cast(c);
            t.dead(B, "Wind Drake");
        }
        "Chekov and McCoy" => {
            let x = hand!("Travel Preparations");
            t.spell(x, Target::Object(c));
            t.held(A, "Forest");
            t.check_pt(c, 4, 4);
        }
        "Chief Warg's Company" => {
            t.phase(A, Step::Upkeep);
            t.token("Wolf", 2, 2);
        }
        "Chishiro, the Shattered Blade" => {
            let x = hand!("Bonesplitter");
            t.cast(x);
            let y = t.token("Spirit", 2, 2);
            assert!(t.kw(y, "Menace"));
        }
        "Chlorophant" => {
            t.phase(A, Step::Upkeep);
            t.check_pt(c, 2, 2);
        }
        "Chronozoa" => {
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            assert_eq!(t.army(A).len(), 2);
            for x in t.army(A) {
                t.check_pt(x, 3, 3);
            }
        }
        "Cinderheart Giant" => {
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            assert_eq!(t.g.player(B).graveyard.len(), 2);
        }
        "Circu, Dimir Lobotomist" => {
            let x = hand!("Wind Drake");
            t.cast(x);
            assert_eq!(t.count(&t.g.player(B).exile, "Forest"), 1);
        }
        "Citystalker Connoisseur" => {
            add(&mut t, B, Zone::Hand, "Shock");
            t.cast(c);
            t.dead(B, "Shock");
            t.tokens("Blood", 1);
        }
        "Clement, the Worrywort" => {
            t.aim = Target::Object(bear);
            let x = hand!("Hill Giant");
            t.cast(x);
            t.held(A, "Runeclaw Bear");
        }
        "Cleric of Life's Bond" => {
            let x = hand!("Drannith Healer");
            t.cast(x);
            t.life(41, 40);
            t.check_pt(c, 3, 3);
        }
        "Cloudstone Curio" => {
            t.aim = Target::Object(bear);
            let x = hand!("Hill Giant");
            t.cast(x);
            t.held(A, "Runeclaw Bear");
        }
        "Coercive Recruiter" => {
            t.aim = Target::Object(baloth);
            t.cast(c);
            assert_eq!(t.g.obj(baloth).controller, A);
            assert!(t.kw(baloth, "Haste"));
        }
        "Coiling Stalker" => {
            t.aim = Target::Object(bear);
            t.hit(c);
            t.check_pt(bear, 3, 3);
        }
        "Colossification" => {
            t.spell(c, Target::Object(bear));
            assert!(t.g.obj(bear).tapped);
            t.check_pt(bear, 22, 22);
        }
        "Comforting Counsel" => {
            let x = hand!("Revitalize");
            t.cast(x);
            assert_eq!(t.g.obj(c).counters.values().sum::<i32>(), 1);
        }
        "Concert Kaboomist" => {
            let x = hand!("Divination");
            t.cast(x);
            t.cast(c);
            t.life(40, 39);
        }
        "Consul's Lieutenant" => {
            t.hit(c);
            t.next();
            t.attack_group(&[c, bear]);
            t.check_pt(bear, 3, 3);
        }
        "Consuming Blob" => {
            t.phase(A, Step::End);
            t.token("Ooze", 2, 3);
        }
        "Consuming Oni" => {
            let x = hand!("Memnite");
            t.phase(A, Step::End);
            t.next();
            t.cast(x);
            t.life(37, 40);
        }
        "Contempt" => {
            t.spell(c, Target::Object(bear));
            t.hit(bear);
            t.held(A, n);
            t.held(A, "Runeclaw Bear");
        }
        "Cosmic Cube" => {
            t.prefer = "Memnite";
            t.attack(bear);
            assert_eq!(t.count(&t.g.battlefield, "Memnite"), 3);
        }
        "Countryside Crusher" => {
            t.phase(A, Step::Upkeep);
            t.dead(A, "Forest");
            t.check_pt(c, 4, 4);
        }
        "Creakwood Liege" => {
            t.phase(A, Step::Upkeep);
            t.token("Worm", 3, 3);
        }
        "Crossway Troublemakers" => {
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            t.life(38, 40);
            t.held(A, "Forest");
        }
        "Crown of Gondor" => {
            let x = hand!("Isamaru, Hound of Konda");
            t.cast(x);
            assert_eq!(t.g.monarch(), Some(A));
        }
        "Crypt Champion" => {
            t.cast(c);
            t.field(A, "Walking Corpse");
            t.field(B, "Runeclaw Bear");
            t.dead(A, n);
        }
        "Crypt Feaster" => {
            for _ in 0..5 {
                grave!("Swamp");
            }
            t.attack(c);
            t.check_pt(c, 5, 4);
        }
        "Cryptid Inspector" => {
            let x = hand!("Proteus Machine");
            t.prefer = "Bear";
            t.turn_up(x);
            t.check_pt(c, 4, 5);
        }
        "Cultivator Colossus" => {
            hand!("Mountain");
            t.cast(c);
            assert_eq!(t.count(&t.g.battlefield, "Mountain"), 7);
            t.held(A, "Wind Drake");
        }
        "Curse Artifact" => {
            t.spell(c, Target::Object(enemy));
            t.phase(B, Step::Upkeep);
            assert!(t.g.player(B).life == 38 || t.g.player(B).graveyard.len() == 2);
        }
        "Curse of Clinging Webs" => {
            let kill = hand!("Murder");
            t.spell(c, Target::Player(B));
            t.spell(kill, Target::Object(baloth));
            assert_eq!(t.count(&t.g.player(B).exile, "Rumbling Baloth"), 1);
            t.token("Spider", 1, 2);
        }
        "Curse of Predation" => {
            t.spell(c, Target::Player(B));
            t.attack(bear);
            t.check_pt(bear, 3, 3);
        }
        "Curse of Stalked Prey" => {
            t.spell(c, Target::Player(B));
            t.hit(bear);
            t.check_pt(bear, 3, 3);
        }
        "Curse of the Restless Dead" => {
            let x = hand!("Island");
            t.spell(c, Target::Player(A));
            t.play(x);
            t.token("Zombie", 2, 2);
        }
        "Curzon Dax, Bound by Blood" => {
            let x = field!("Goblin Piker");
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(x));
            t.life(40, 39);
        }
        "Cutthroat Negotiator" => {
            add(&mut t, A, Zone::Library, "Shock");
            t.attack(c);
            let x = t.tokens("Treasure", 1)[0];
            assert!(t.g.obj(x).tapped);
            t.held(A, "Shock");
            t.held(B, "Forest");
        }
        "Cyclone Summoner" => {
            t.cast(c);
            t.held(A, "Runeclaw Bear");
            t.held(B, "Rumbling Baloth");
            t.held(B, "Wind Drake");
            t.field(A, n);
        }
        "Cyclops Gladiator" => {
            t.aim = Target::Object(baloth);
            t.attack(c);
            t.dead(B, "Rumbling Baloth");
        }
        "Dancing Sword" => {
            let kill = hand!("Murder");
            t.equip(c, bear);
            t.spell(kill, Target::Object(bear));
            t.check_pt(c, 2, 1);
        }
        "Daxos's Torment" => {
            let y = hand!("Pacifism");
            t.spell(y, Target::Object(baloth));
            t.check_pt(c, 5, 5);
            assert!(t.kw(c, "Flying"));
        }
        "Dead Man's Chest" => {
            let kill = hand!("Murder");
            t.spell(c, Target::Object(baloth));
            t.spell(kill, Target::Object(baloth));
            assert_eq!(t.g.player(B).exile.len(), 4);
        }
        "Deadly Grub" => {
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            let x = t.token("Insect", 6, 1);
            assert!(t.kw(x, "Shroud"));
        }
        "Death Match" => {
            t.aim = Target::Object(baloth);
            let x = hand!("Memnite");
            t.cast(x);
            t.check_pt(baloth, 1, 1);
        }
        "Death-Rattle Oni" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(baloth));
            t.cast(c);
            t.dead(B, "Rumbling Baloth");
            t.check_pt(drake, 2, 2);
        }
        "Deathbringer Liege" => {
            let y = hand!("Walking Corpse");
            let x = hand!("Twiddle");
            t.spell(x, Target::Object(baloth));
            t.aim = Target::Object(baloth);
            t.cast(y);
            t.dead(B, "Rumbling Baloth");
        }
        "Deathgorge Scavenger" => {
            t.aim = Target::Object(t.g.player(A).graveyard[0]);
            t.cast(c);
            t.life(42, 40);
            assert_eq!(t.count(&t.g.player(A).exile, "Walking Corpse"), 1);
        }
        "Deathless Knight" => {
            let x = hand!("Revitalize");
            t.cast(x);
            t.held(A, n);
        }
        "Decomposition" => {
            let x = field!("Walking Corpse");
            let kill = hand!("Murder");
            t.spell(c, Target::Object(x));
            t.spell(kill, Target::Object(x));
            t.life(38, 40);
        }
        "Demonic Ruckus" => {
            let kill = hand!("Murder");
            t.spell(c, Target::Object(bear));
            t.spell(kill, Target::Object(bear));
            t.dead(A, n);
            t.held(A, "Forest");
        }
        "Depthshaker Titan" => {
            let x = field!("Prismatic Lens");
            t.aim = Target::Object(x);
            t.cast(c);
            t.check_pt(x, 3, 3);
            t.phase(A, Step::End);
            t.dead(A, "Prismatic Lens");
        }
        "Descent into Avernus" => {
            t.phase(A, Step::Upkeep);
            assert_eq!(t.g.obj(c).counters.values().sum::<i32>(), 2);
            t.life(38, 38);
            t.tokens("Treasure", 2);
            assert_eq!(t.army(B).len(), 2);
        }
        "Desert's Hold" => {
            grave!("Desert");
            t.spell(c, Target::Object(baloth));
            t.life(43, 40);
        }
        "Detention Sphere" => {
            t.aim = Target::Object(enemy);
            t.cast(c);
            assert_eq!(t.count(&t.g.player(A).exile, "Memnite"), 1);
            assert_eq!(t.count(&t.g.player(B).exile, "Memnite"), 1);
        }
        "Deus of Calamity" => {
            t.hit(c);
            t.dead(B, "Island");
        }
        "Diabolic Servitude" => {
            t.cast(c);
            t.field(A, "Walking Corpse");
        }
        "Dire Fleet Warmonger" => {
            t.prefer = "Memnite";
            t.phase(A, Step::BeginCombat);
            t.dead(A, "Memnite");
            t.check_pt(c, 5, 5);
            assert!(t.kw(c, "Trample"));
        }
        "Dire Undercurrents" => {
            let x = hand!("Walking Corpse");
            t.cast(x);
            assert_eq!(t.hand(B), 1);
        }
        "Director Nick Fury" => {
            add(&mut t, A, Zone::Library, "Spectacular Spider-Man");
            t.attack(bear);
            t.held(A, "Spectacular Spider-Man");
        }
        "Diregraf Colossus" => {
            let x = hand!("Walking Corpse");
            t.cast(x);
            let z = t.token("Zombie", 2, 2);
            assert!(t.g.obj(z).tapped);
        }
        "Discreet Retreat" => {
            let x = hand!("Siren Stormtamer");
            t.spell(c, Target::Object(t.field(A, "Island")));
            t.cast(x);
            t.life(39, 40);
            t.held(A, "Forest");
        }
        "Doc Ock's Tentacles" => {
            let x = hand!("Shivan Dragon");
            t.cast(x);
            assert_eq!(t.g.obj(c).attached_to, Some(t.field(A, "Shivan Dragon")));
        }
        "Doctor Doom" => {
            t.cast(c);
            for id in t.tokens("Robot", 2) {
                t.check_pt(id, 3, 3);
            }
        }
        "Dog Walker" => {
            t.turn_up(c);
            for x in t.tokens("Dog", 2) {
                t.check_pt(x, 1, 1);
                assert!(t.g.obj(x).tapped);
            }
        }
        "Dokuchi Silencer" => {
            hand!("Hill Giant");
            t.aim = Target::Object(baloth);
            t.hit(c);
            t.dead(A, "Hill Giant");
            t.dead(B, "Rumbling Baloth");
        }
        "Dragonborn Champion" => {
            t.hit(c);
            t.held(A, "Forest");
        }
        "Dragonfly Swarm" => {
            grave!("Environmental Sciences");
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            t.held(A, "Forest");
        }
        "Dragonologist" => {
            t.cast(c);
            t.held(A, "Shock");
        }
        "Drannith Healer" => {
            let cycle = hand!("Drannith Stinger");
            t.aim = Target::Object(bear);
            t.activate(cycle);
            t.held(A, "Forest");
            t.life(41, 40);
        }
        "Drannith Stinger" => {
            let cycle = hand!("Drannith Healer");
            t.aim = Target::Object(bear);
            t.activate(cycle);
            t.held(A, "Forest");
            t.life(40, 39);
        }
        "Dread Cacodemon" => {
            t.cast(c);
            t.dead(B, "Rumbling Baloth");
            t.dead(B, "Wind Drake");
            t.dead(B, "Memnite");
            assert!(t.g.obj(bear).tapped && t.g.obj(bot).tapped);
        }
        "Dreadhorde Invasion" => {
            t.phase(A, Step::Upkeep);
            t.life(39, 40);
            t.token("Army", 1, 1);
        }
        "Dream Eater" => {
            t.aim = Target::Object(baloth);
            t.cast(c);
            t.held(B, "Rumbling Baloth");
        }
        "Dreamshaper Shaman" => {
            t.prefer = "Memnite";
            t.phase(A, Step::End);
            t.dead(A, "Memnite");
            t.field(A, "Wind Drake");
        }
        "Dredger's Insight" => {
            let z = hand!("Raise Dead");
            t.spell(z, Target::Object(t.g.player(A).graveyard[0]));
            t.life(41, 40);
        }
        "Dromar, the Banisher" => {
            field!("Goblin Piker");
            t.hit(c);
            t.held(A, "Goblin Piker");
        }
        "Drumbellower" => {
            t.hit(bear);
            assert!(t.g.obj(bear).tapped);
            t.phase(B, Step::Upkeep);
            assert!(!t.g.obj(bear).tapped);
        }
        "Dundoolin Weaver" => {
            t.cast(c);
            t.held(A, "Walking Corpse");
        }
        "Dunerider Outlaw" => {
            t.hit(c);
            t.phase(A, Step::End);
            t.check_pt(c, 2, 2);
        }
        "Durnan of the Yawning Portal" => {
            t.prefer = "Wind Drake";
            t.attack(c);
            assert_eq!(t.count(&t.g.player(A).exile, "Wind Drake"), 1);
        }
        "Duskana, the Rage Mother" => {
            t.cast(c);
            t.held(A, "Forest");
            assert_eq!(t.hand(A), 1);
        }
        "Duskmantle Seer" => {
            add(&mut t, A, Zone::Library, "Shock");
            t.phase(A, Step::Upkeep);
            t.life(39, 37);
            t.held(A, "Shock");
            t.held(B, "Wind Drake");
        }
        "Dwarven Mattock" => {
            let x = field!("Dwarven Trader");
            t.cast(c);
            let id = t.field(A, n);
            assert_eq!(t.g.obj(id).attached_to, Some(x));
            t.check_pt(x, 3, 3);
        }
        "Dystopia" => {
            t.phase(B, Step::Upkeep);
            t.dead(B, "Rumbling Baloth");
        }
        "Dáin of the Ancient Halls" => {
            t.attack(c);
            t.life(40, 39);
        }
        "Edea, Possessed Sorceress" => {
            t.aim = Target::Object(baloth);
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.g.obj(baloth).controller, A);
            assert!(t.kw(baloth, "Haste"));
        }
        "Edward Kenway" => {
            let x = field!("Siren Stormtamer");
            t.hit(x);
            t.phase(A, Step::End);
            t.tokens("Treasure", 1);
        }
        "Efreet Weaponmaster" => {
            t.aim = Target::Object(bear);
            t.cast(c);
            t.check_pt(bear, 5, 2);
        }
        "Elder Brain" => {
            t.attack(c);
            assert_eq!(t.count(&t.g.player(B).exile, "Island"), 1);
            assert_eq!(t.count(&t.g.player(B).exile, "Swamp"), 1);
            t.held(B, "Forest");
            t.held(B, "Wind Drake");
        }
        "Elder Deep-Fiend" => {
            t.flash_window(c);
            t.aim = Target::Object(baloth);
            t.cast(c);
            assert!(t.g.obj(baloth).tapped);
        }
        "Elderfang Venom" => {
            let x = field!("Llanowar Elves");
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(x));
            t.life(41, 39);
        }
        "Electropotence" => {
            let x = hand!("Runeclaw Bear");
            t.cast(x);
            t.life(40, 38);
        }
        "Elektra, Daughter of the Hand" => {
            t.aim = Target::Object(drake);
            t.cast(c);
            t.dead(B, "Wind Drake");
        }
        "Elemental Mascot" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            t.check_pt(c, 2, 4);
        }
        "Elkin Lair" => {
            t.phase(B, Step::Upkeep);
            assert_eq!(t.hand(B), 1);
            assert_eq!(t.g.player(B).exile.len(), 1);
        }
        "Encumbered Reejerey" => {
            t.cast(c);
            let id = t.field(A, n);
            t.check_pt(id, 2, 1);
            t.next();
            t.attack(id);
            t.check_pt(id, 3, 2);
        }
        "Endless Foot Assault" => {
            t.attack(bear);
            let x = t.token("Ninja", 1, 1);
            assert!(t.g.obj(x).tapped);
        }
        "Enigmatic Incarnation" => {
            let x = hand!("Pacifism");
            t.spell(x, Target::Object(baloth));
            t.phase(A, Step::End);
            t.dead(A, "Pacifism");
            t.field(A, "Wind Drake");
        }
        "Enormous Energy Blade" => {
            t.equip(c, bear);
            assert!(t.g.obj(bear).tapped);
            t.check_pt(bear, 6, 2);
        }
        "Equilibrium Adept" => {
            t.cast(c);
            assert_eq!(t.count(&t.g.player(A).exile, "Forest"), 1);
            assert!(t.granted(A, t.g.player(A).exile[0]));
        }
        "Eriette of the Charmed Apple" => {
            let x = hand!("Pacifism");
            t.spell(x, Target::Object(baloth));
            t.phase(A, Step::End);
            t.life(41, 39);
        }
        "Eris, Roar of the Storm" => {
            let spell = hand!("Shock");
            let y = hand!("Memnite");
            let z = hand!("Memnite");
            t.cast(y);
            t.cast(z);
            let y = t.token("Dragon", 4, 4);
            assert!(t.kw(y, "Flying"));
            t.prowess(c, spell, 4, 4);
        }
        "Errand-Rider of Gondor" => {
            field!("Isamaru, Hound of Konda");
            t.cast(c);
            t.held(A, "Forest");
        }
        "Esika's Chariot" => {
            t.cast(c);
            for id in t.tokens("Cat", 2) {
                t.check_pt(id, 2, 2);
            }
        }
        "Estinien Varlineau" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            t.check_pt(c, 4, 4);
            assert!(t.kw(c, "Flying"));
        }
        "Ethrimik, Imagined Fiend" => {
            t.cast(c);
            assert!(t.g.battlefield.iter().any(|&id| t.g.is_face_down(id)));
            assert_eq!(t.g.player(A).graveyard.len(), 3);
            t.check_pt(bear, 3, 3);
        }
        "Evelyn, the Covetous" => {
            t.cast(c);
            assert_eq!(t.count(&t.g.player(A).exile, "Forest"), 1);
            assert_eq!(t.count(&t.g.player(B).exile, "Forest"), 1);
        }
        "Exclusion Ritual" => {
            t.aim = Target::Object(baloth);
            t.cast(c);
            assert_eq!(t.count(&t.g.player(B).exile, "Rumbling Baloth"), 1);
        }
        "Exhibition Tidecaller" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            assert_eq!(t.g.player(B).library.len(), 22);
            t.dead(B, "Forest");
        }
        "Experiment Twelve" => {
            let id = t.turn_up(c);
            t.check_pt(id, 8, 8);
        }
        "Exsanguinator Cavalry" => {
            t.hit(c);
            t.check_pt(c, 3, 4);
            t.tokens("Blood", 1);
        }
        "Extinguisher Battleship" => {
            let x = field!("Prismatic Lens");
            t.aim = Target::Object(x);
            t.cast(c);
            t.dead(A, "Prismatic Lens");
            t.dead(A, "Runeclaw Bear");
            t.dead(B, "Wind Drake");
            t.dead(B, "Rumbling Baloth");
        }
        "Exuberant Wolfbear" => {
            let x = field!("Elite Vanguard");
            t.aim = Target::Object(x);
            t.attack(c);
            t.check_pt(x, 4, 4);
        }
        "Eye of Nidhogg" => {
            let kill = hand!("Murder");
            t.spell(c, Target::Object(bear));
            t.spell(kill, Target::Object(bear));
            t.held(A, n);
        }
        "Ezekiel Sims, Spider-Totem" => {
            t.phase(A, Step::BeginCombat);
            t.check_pt(c, 5, 7);
        }
        "Falcon's Wing Harness" => {
            t.aim = Target::Object(bear);
            t.cast(c);
            let id = t.field(A, n);
            assert_eq!(t.g.obj(id).attached_to, Some(bear));
            t.check_pt(bear, 3, 3);
            assert!(t.kw(bear, "Flying"));
        }
        "Fanatic of the Harrowing" => {
            hand!("Mountain");
            t.cast(c);
            t.dead(A, "Mountain");
            t.held(A, "Forest");
            assert_eq!(t.hand(B), 1);
        }
        "Faramir, Steward of Gondor" => {
            let x = hand!("Doctor Doom");
            t.cast(x);
            assert_eq!(t.g.monarch(), Some(A));
        }
        "Fathom Fleet Captain" => {
            field!("Siren Stormtamer");
            t.attack(c);
            let x = t.token("Pirate", 2, 2);
            assert!(t.kw(x, "Menace"));
        }
        "Fecund Greenshell" => {
            let x = hand!("Giant Spider");
            t.cast(x);
            assert_eq!(t.count(&t.g.battlefield, "Forest"), 7);
        }
        "Feline Sovereign" => {
            t.aim = Target::Object(enemy);
            t.hit(c);
            t.dead(B, "Memnite");
        }
        "Felisa, Fang of Silverquill" => {
            let kill = hand!("Murder");
            let x = hand!("Travel Preparations");
            t.spell(x, Target::Object(bear));
            t.spell(kill, Target::Object(bear));
            assert_eq!(t.army(A).len(), 1);
            t.check_pt(t.army(A)[0], 2, 1);
        }
        "Festering Wound" => {
            t.spell(c, Target::Object(baloth));
            let id = t.field(A, n);
            t.phase(A, Step::Upkeep);
            assert_eq!(t.g.obj(id).counters.values().sum::<i32>(), 1);
        }
        "Fey Steed" => {
            t.aim = Target::Object(bear);
            t.attack_group(&[c, bear]);
            assert!(t.kw(bear, "Indestructible"));
        }
        "Fiendlash" => {
            let x = hand!("Shock");
            t.equip(c, bear);
            t.spell(x, Target::Object(bear));
            t.life(40, 36);
        }
        "Finneas, Ace Archer" => {
            let x = field!("Hare Apparent");
            field!("Rumbling Baloth");
            t.attack(c);
            assert!(!t.g.obj(c).tapped);
            t.check_pt(x, 3, 3);
            t.held(A, "Forest");
            t.check_pt(bear, 2, 2);
        }
        "Fire Nation Salvagers" => {
            t.aim = Target::Object(bear);
            t.cast(c);
            t.check_pt(bear, 3, 3);
        }
        "Firemane Commando" => {
            t.attack_group(&[bear, bot]);
            t.held(A, "Forest");
        }
        "Fleeting Aven" => {
            let cycle = hand!("Drannith Healer");
            t.aim = Target::Object(bear);
            t.activate(cycle);
            t.held(A, "Forest");
            t.held(A, n);
        }
        "Flickering Hound" => {
            t.aim = Target::Object(bear);
            let x = hand!("Memnite");
            t.cast(x);
            assert!(t.field(A, "Runeclaw Bear") != bear);
        }
        "Flourishing Fox" => {
            let cycle = hand!("Drannith Healer");
            t.aim = Target::Object(bear);
            t.activate(cycle);
            t.held(A, "Forest");
            t.check_pt(c, 2, 2);
        }
        "Foot Chopper" => {
            t.cast(c);
            let x = t.token("Ninja", 1, 1);
            let id = t.field(A, n);
            assert_eq!(t.g.obj(id).attached_to, Some(x));
            assert!(t.kw(x, "Flying"));
        }
        "Forceful Cultivator" => {
            t.prefer = "Forest";
            t.cast(c);
            assert_eq!(t.count(&t.g.battlefield, "Forest"), 7);
        }
        "Forerunner of the Coalition" => {
            add(&mut t, A, Zone::Library, "Siren Stormtamer");
            t.cast(c);
            assert_eq!(
                t.g.obj(*t.g.player(A).library.last().unwrap()).card.name,
                "Siren Stormtamer"
            );
        }
        "Forerunner of the Empire" => {
            add(&mut t, A, Zone::Library, "Colossal Dreadmaw");
            t.cast(c);
            assert_eq!(
                t.g.obj(*t.g.player(A).library.last().unwrap()).card.name,
                "Colossal Dreadmaw"
            );
        }
        "Forerunner of the Legion" => {
            add(&mut t, A, Zone::Library, "Child of Night");
            t.cast(c);
            assert_eq!(
                t.g.obj(*t.g.player(A).library.last().unwrap()).card.name,
                "Child of Night"
            );
        }
        "Forlorn Pseudamma" => {
            t.hit(c);
            t.phase(A, Step::Upkeep);
            t.token("Zombie", 2, 2);
        }
        "Frodo, Determined Hero" => {
            let x = field!("Swiftfoot Boots");
            t.cast(c);
            let id = t.field(A, n);
            assert_eq!(t.g.obj(x).attached_to, Some(id));
        }
        "Froghemoth" => {
            t.hit(c);
            t.check_pt(c, 5, 5);
            assert_eq!(t.count(&t.g.player(B).exile, "Runeclaw Bear"), 1);
        }
        "Frostpyre Arcanist" => {
            t.cast(c);
            t.held(A, "Shock");
        }
        "Fugitive Codebreaker" => {
            hand!("Mountain");
            let id = t.turn_up(c);
            t.dead(A, "Mountain");
            assert_eq!(t.hand(A), 3);
            let spell =
                *t.g.player(A)
                    .hand
                    .iter()
                    .find(|&&x| t.g.obj(x).card.name == "Shock")
                    .unwrap();
            t.prowess(id, spell, 2, 1);
        }
        "Furnace Punisher" => {
            t.phase(B, Step::Upkeep);
            t.life(40, 38);
        }
        "Gadget Technician" => {
            t.cast(c);
            let x = t.token("Thopter", 1, 1);
            assert!(t.kw(x, "Flying"));
        }
        "Gadrak, the Crown-Scourge" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(enemy));
            t.phase(A, Step::End);
            t.tokens("Treasure", 1);
        }
        "Gagh Slinger" => {
            let x = hand!("Goblin Piker");
            t.cast(x);
            t.life(40, 39);
        }
        "Galion, Elvenking's Butler" => {
            t.aim = Target::Object(bear);
            t.attack(c);
            t.check_pt(bear, 4, 4);
        }
        "Gallia of the Endless Dance" => {
            hand!("Mountain");
            t.attack_group(&[bear, bot, c]);
            t.dead(A, "Mountain");
            t.held(A, "Forest");
            t.held(A, "Wind Drake");
        }
        "Galvanoth" => {
            add(&mut t, A, Zone::Library, "Shock");
            t.phase(A, Step::Upkeep);
            t.life(40, 38);
            assert_eq!(t.count(&t.g.player(A).graveyard, "Shock"), 2);
        }
        "Gandalf the Grey" => {
            t.aim = Target::Object(baloth);
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            assert!(t.g.obj(baloth).tapped);
        }
        "Gandalf, Shadow's Foe" => {
            let x = t.field(A, "Forest");
            t.aim = Target::Object(x);
            t.cast(c);
            assert!(!t.g.battlefield.contains(&x));
            assert_eq!(t.count(&t.g.battlefield, "Forest"), 6);
        }
        "Gargos, Vicious Watcher" => {
            t.aim = Target::Object(baloth);
            let x = hand!("Giant Growth");
            t.spell(x, Target::Object(c));
            t.dead(B, "Rumbling Baloth");
        }
        "Garruk's Harbinger" => {
            let kill = add(&mut t, B, Zone::Hand, "Murder");
            let shock = add(&mut t, B, Zone::Hand, "Shock");
            for _ in 0..3 {
                add(&mut t, B, Zone::Battlefield, "Swamp");
            }
            add(&mut t, B, Zone::Battlefield, "Mountain");
            let friendly = hand!("Murder");
            t.prefer = "Wind Drake";
            t.hit(c);
            t.held(A, "Wind Drake");
            let id = t.field(A, n);
            assert!(t
                .g
                .clone()
                .submit(A, Action::cast(friendly, vec![Target::Object(id)]))
                .is_ok());
            t.phase(B, Step::Main1);
            assert!(t
                .g
                .clone()
                .submit(B, Action::cast(kill, vec![Target::Object(bear)]))
                .is_ok());
            assert!(t
                .g
                .clone()
                .submit(B, Action::cast(kill, vec![Target::Object(id)]))
                .is_err());
            assert_eq!(
                t.g.clone()
                    .submit(B, Action::cast(shock, vec![Target::Object(id)]))
                    .is_ok(),
                true
            );
        }
        "Gate Colossus" => {
            let x = hand!("Azorius Guildgate");
            t.play(x);
            assert_eq!(t.g.obj(*t.g.player(A).library.last().unwrap()).card.name, n);
        }
        "Gate to the Aether" => {
            t.phase(B, Step::Upkeep);
            t.field(B, "Forest");
        }
        "Gempalm Avenger" => {
            let x = field!("Elite Vanguard");
            t.activate(c);
            assert!(t.kw(x, "FirstStrike"));
            t.check_pt(x, 3, 2);
            t.check_pt(bear, 2, 2);
        }
        "Gempalm Incinerator" => {
            field!("Goblin Piker");
            t.aim = Target::Object(drake);
            t.activate(c);
            assert_eq!(t.g.obj(drake).damage, 1);
        }
        "Gempalm Polluter" => {
            field!("Walking Corpse");
            t.activate(c);
            t.life(40, 39);
        }
        "Gempalm Sorcerer" => {
            let x = field!("Fugitive Wizard");
            t.activate(c);
            assert!(t.kw(x, "Flying") && !t.kw(bear, "Flying"));
        }
        "Gempalm Strider" => {
            let x = field!("Llanowar Elves");
            t.activate(c);
            t.check_pt(x, 3, 3);
            t.check_pt(bear, 2, 2);
        }
        "Genemorph Imago" => {
            t.aim = Target::Object(bear);
            let x = hand!("Forest");
            t.play(x);
            t.check_pt(bear, 6, 6);
        }
        "Generous Patron" => {
            t.aim = Target::Object(drake);
            t.cast(c);
            t.check_pt(drake, 3, 3);
            t.held(A, "Forest");
        }
        "Gev, Scaled Scorch" => {
            let x = hand!("Rootwalla");
            t.cast(x);
            t.life(40, 39);
        }
        "Ghyrson Starn, Kelermorph" => {
            t.hit(bot);
            t.life(40, 37);
        }
        "Giant's Grasp" => {
            let x = field!("Hill Giant");
            t.aim = Target::Object(baloth);
            t.spell(c, Target::Object(x));
            assert_eq!(t.g.obj(baloth).controller, A);
        }
        "Girder Goons" => {
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            let x = t.token("Rogue", 2, 2);
            assert!(t.g.obj(x).tapped);
        }
        "Gisa and Geralf" => {
            t.cast(c);
            assert_eq!(t.g.player(A).graveyard.len(), 6);
            assert!(t.granted(A, t.g.player(A).graveyard[0]));
        }
        "Glamdring" => {
            hand!("Shock");
            t.equip(c, bear);
            t.hit(bear);
            t.life(40, 35);
        }
        "Glimmer Seeker" => {
            t.hit(c);
            t.token("Glimmer", 1, 1);
        }
        "Gloomshrieker" => {
            t.cast(c);
            t.held(A, "Walking Corpse");
        }
        "Glorious Protector" => {
            t.cast(c);
            assert_eq!(t.count(&t.g.player(A).exile, "Runeclaw Bear"), 1);
            assert_eq!(t.count(&t.g.player(A).exile, "Memnite"), 1);
        }
        "Gnoll Hunter" => {
            let x = field!("Rumbling Baloth");
            t.attack_group(&[c, x]);
            t.check_pt(c, 3, 3);
        }
        "Goblin Rabblemaster" => {
            t.phase(A, Step::BeginCombat);
            let x = t.token("Goblin", 1, 1);
            assert!(t.kw(x, "Haste"));
        }
        "Goblin Researcher" => {
            t.cast(c);
            assert_eq!(t.count(&t.g.player(A).exile, "Forest"), 1);
            let id = t.field(A, n);
            t.next();
            t.hit(id);
            assert!(t.granted(A, t.g.player(A).exile[0]));
        }
        "Godo, Bandit Warlord" => {
            add(&mut t, A, Zone::Library, "Bonesplitter");
            t.cast(c);
            t.field(A, "Bonesplitter");
        }
        "Golden-Tail Trainer" => {
            let x = field!("Bonesplitter");
            t.equip(x, bear);
            t.attack(c);
            t.check_pt(bear, 5, 3);
        }
        "Goreclaw, Terror of Qal Sisma" => {
            t.attack(c);
            t.check_pt(c, 5, 4);
            assert!(t.kw(c, "Trample"));
            t.check_pt(bear, 2, 2);
        }
        "Gorma, the Gullet" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(bot));
            t.check_pt(c, 2, 2);
        }
        "Graft Surgeon" => {
            let kill = hand!("Murder");
            t.cast(c);
            let id = t.field(A, n);
            t.aim = Target::Object(bear);
            t.spell(kill, Target::Object(id));
            t.check_pt(bear, 3, 3);
        }
        "Grakmaw, Skyclave Ravager" => {
            let kill = hand!("Murder");
            t.cast(c);
            let id = t.field(A, n);
            t.spell(kill, Target::Object(id));
            t.token("Hydra", 3, 3);
        }
        "Gray and Adira, Forever Joined" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            t.aim = Target::Object(bear);
            t.phase(A, Step::BeginCombat);
            t.token("Bear", 2, 2);
        }
        "Great Unclean One" => {
            t.phase(A, Step::End);
            t.life(40, 38);
            t.token("Demon", 1, 3);
        }
        "Growing Dread" => {
            t.cast(c);
            assert!(t.g.battlefield.iter().any(|&id| t.g.is_face_down(id)));
            assert_eq!(t.g.player(A).graveyard.len(), 3);
        }
        "Gruff Triplets" => {
            t.cast(c);
            assert_eq!(t.army(A).len(), 2);
            for x in t.army(A) {
                assert_eq!(t.g.obj(x).card.name, n);
                t.check_pt(x, 3, 3);
            }
        }
        "Guardian of Tazeem" => {
            let x = hand!("Island");
            t.aim = Target::Object(baloth);
            t.play(x);
            assert!(t.g.obj(baloth).tapped);
            t.phase(B, Step::Upkeep);
            assert!(t.g.obj(baloth).tapped);
        }
        "Guild Feud" => {
            t.phase(A, Step::Upkeep);
            t.dead(A, "Wind Drake");
            t.dead(B, "Wind Drake");
            assert_eq!(t.g.player(A).library.len(), 22);
        }
        "Guild Summit" => {
            let x = field!("Azorius Guildgate");
            t.cast(c);
            assert!(t.g.obj(x).tapped);
            t.held(A, "Forest");
        }
        "Guiltfeeder" => {
            t.hit(c);
            t.life(40, 39);
        }
        "Guru Pathik" => {
            add(&mut t, A, Zone::Library, "Environmental Sciences");
            t.cast(c);
            t.held(A, "Environmental Sciences");
        }
        "Gut, True Soul Zealot" => {
            t.prefer = "Memnite";
            t.attack(bear);
            t.dead(A, "Memnite");
            t.token("Skeleton", 4, 1);
        }
        "Gwyllion Hedge-Mage" => {
            t.aim = Target::Object(baloth);
            t.cast(c);
            t.token("Kithkin", 1, 1);
            t.check_pt(baloth, 3, 3);
        }
        "Gyruda, Doom of Depths" => {
            t.cast(c);
            assert_eq!(t.g.player(A).library.len(), 21);
            assert_eq!(t.g.player(B).library.len(), 21);
            assert_eq!(t.count(&t.g.battlefield, "Memnite"), 3);
        }
        "Hag Hedge-Mage" => {
            t.cast(c);
            assert_eq!(t.hand(B), 1);
            assert_eq!(t.g.player(A).graveyard.len(), 1);
            assert!(matches!(
                t.g.obj(*t.g.player(A).library.last().unwrap())
                    .card
                    .name
                    .as_str(),
                "Shock" | "Walking Corpse"
            ));
        }
        "Halana, Kessig Ranger" => {
            t.aim = Target::Object(baloth);
            let x = hand!("Runeclaw Bear");
            t.cast(x);
            assert_eq!(t.g.obj(baloth).damage, 2);
        }
        "Haliya, Guided by Light" => {
            let x = hand!("Memnite");
            t.cast(x);
            t.life(41, 40);
        }
        "Hallowed Haunting" => {
            let x = hand!("Glorious Anthem");
            t.cast(x);
            t.token("Spirit", 2, 2);
        }
        "Harbin, Vanguard Aviator" => {
            let mut ids = vec![c];
            for _ in 0..5 {
                ids.push(field!("Elite Vanguard"));
            }
            t.attack_group(&ids);
            t.check_pt(bear, 3, 3);
            assert!(t.kw(bear, "Flying"));
        }
        "Harness the Storm" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            t.life(40, 36);
        }
        "Havi, the All-Father" => {
            grave!("Isamaru, Hound of Konda");
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            let x = t.field(A, "Isamaru, Hound of Konda");
            assert!(t.g.obj(x).tapped);
        }
        "Hazardroot Herbalist" => {
            t.aim = Target::Object(bear);
            t.attack(bear);
            t.check_pt(bear, 3, 2);
        }
        "Hazel's Brewmaster" => {
            t.aim = Target::Object(t.g.player(A).graveyard[0]);
            t.cast(c);
            t.tokens("Food", 1);
            assert_eq!(t.count(&t.g.player(A).exile, "Walking Corpse"), 1);
        }
        "Hazezon Tamar" => {
            t.cast(c);
            t.tokens("Sand", 0);
            t.phase(A, Step::Upkeep);
            t.tokens("Sand", 36);
        }
        "Headless Specter" => {
            t.hit(c);
            assert_eq!(t.hand(B), 1);
            assert_eq!(t.g.player(B).graveyard.len(), 2);
        }
        "Heidegger, Shinra Executive" => {
            field!("Elite Vanguard");
            t.aim = Target::Object(bear);
            t.phase(A, Step::BeginCombat);
            t.check_pt(bear, 4, 2);
        }
        "Hellspur Posse Boss" => {
            t.cast(c);
            for x in t.tokens("Mercenary", 2) {
                t.check_pt(x, 1, 1);
                assert!(t.kw(x, "Haste"));
            }
        }
        "Helm of the Host" => {
            t.equip(c, bear);
            t.phase(A, Step::BeginCombat);
            let x = t.token("Bear", 2, 2);
            assert!(t.kw(x, "Haste"));
        }
        "Herald of Ilharg" => {
            let x = hand!("Colossal Dreadmaw");
            t.cast(x);
            t.check_pt(c, 5, 5);
            t.life(40, 38);
        }
        "Herald of the Forgotten" => {
            grave!("Drannith Healer");
            t.cast(c);
            t.field(A, "Drannith Healer");
        }
        "Hercules, Olympian Hero" => {
            t.attack(c);
            t.check_pt(c, 4, 4);
            assert!(t.kw(c, "Indestructible"));
        }
        "Hermes, Overseer of Elpis" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            let y = t.token("Bird", 1, 1);
            assert!(t.kw(y, "Flying") && t.kw(y, "Vigilance"));
        }
        "Hexhaven Invigorator" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(c));
            assert_eq!(t.g.player(A).library.len(), 23);
            assert_eq!(
                t.count(&t.g.battlefield, "Forest") + t.count(&t.g.battlefield, "Plains"),
                14
            );
        }
        "Hexplate Wallbreaker" => {
            t.equip(c, bear);
            t.attack(bear);
            assert!(!t.g.obj(bear).tapped);
            t.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
            assert_eq!(t.g.active, A);
            t.life(40, 36);
        }
        "Hidden Ancients" => {
            let x = add(&mut t, B, Zone::Hand, "Rancor");
            add(&mut t, B, Zone::Battlefield, "Forest");
            t.phase(B, Step::Main1);
            t.spell(x, Target::Object(baloth));
            t.check_pt(c, 5, 5);
        }
        "Hidden Dragonslayer" => {
            t.aim = Target::Object(baloth);
            let x = t.turn_up(c);
            t.dead(B, "Rumbling Baloth");
            t.check_pt(x, 3, 2);
        }
        "Hidden Gibbons" => {
            let x = add(&mut t, B, Zone::Hand, "Twiddle");
            t.phase(B, Step::Main1);
            t.spell(x, Target::Object(baloth));
            t.check_pt(c, 4, 4);
        }
        "Hobgoblin Captain" => {
            t.attack_group(&[c, bear, bot]);
            assert!(t.kw(c, "FirstStrike"));
        }
        "Honored Dreyleader" => {
            field!("Hazel's Brewmaster");
            t.cast(c);
            let id = t.field(A, n);
            t.check_pt(id, 2, 2);
        }
        "Hooded Hydra" => {
            let kill = hand!("Murder");
            t.cast_x(c, 3);
            let id = t.field(A, n);
            t.spell(kill, Target::Object(id));
            for x in t.tokens("Snake", 3) {
                t.check_pt(x, 1, 1);
            }
        }
        "Hook Horror" => {
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            let id = t.field(A, n);
            assert!(id != c);
            t.check_pt(id, 2, 2);
        }
        "Hordewing Skaab" => {
            hand!("Mountain");
            t.prefer = "Mountain";
            t.hit(c);
            t.dead(A, "Mountain");
            t.held(A, "Forest");
        }
        "Howler's Heavy" => {
            t.aim = Target::Object(baloth);
            t.activate(c);
            t.check_pt(baloth, 1, 4);
        }
        "Hulk, Strongest There Is" => {
            t.cast(c);
            let id = t.field(A, n);
            t.phase(A, Step::Upkeep);
            assert_eq!(t.g.obj(id).counters.values().sum::<i32>(), 2);
        }
        "Hunted Bonebrute" => {
            t.cast(c);
            assert_eq!(t.army(B).len(), 2);
            for x in t.army(B) {
                t.check_pt(x, 1, 1);
                assert!(t.g.characteristics(x).types.has_subtype("Dog"));
            }
            let x = t.field(A, n);
            t.next();
            t.attack(x);
            t.challenge_menace(x);
            t.run(Action::DeclareBlockers {
                blocks: vec![(baloth, x), (drake, x)],
            });
            t.phase(A, Step::Main2);
            t.dead(A, n);
            t.life(40, 37);
        }
        "Icewrought Sentry" => {
            t.aim = Target::Object(baloth);
            t.attack(c);
            assert!(t.g.obj(baloth).tapped);
            t.check_pt(c, 4, 4);
        }
        "Idyllic Grange" => {
            t.aim = Target::Object(bear);
            t.play(c);
            t.check_pt(bear, 3, 3);
        }
        "Ilharg, the Raze-Boar" => {
            hand!("Hill Giant");
            t.attack(c);
            let x = t.field(A, "Hill Giant");
            assert!(t.g.obj(x).tapped);
            t.phase(A, Step::End);
            t.held(A, "Hill Giant");
            t.life(40, 31);
        }
        "Imotekh the Stormlord" => {
            grave!("Memnite");
            let x = hand!("Raise Dead");
            t.spell(x, Target::Object(t.g.player(A).graveyard[2]));
            t.tokens("Necron", 2);
        }
        "Impetuous Protege" => {
            let x = hand!("Twiddle");
            t.spell(x, Target::Object(baloth));
            t.attack(c);
            t.check_pt(c, 4, 4);
        }
        "Impostor Syndrome" => {
            t.hit(bear);
            t.token("Bear", 2, 2);
        }
        "Iname as One" => {
            add(&mut t, A, Zone::Library, "Kami of False Hope");
            t.cast(c);
            t.field(A, "Kami of False Hope");
        }
        "Incendiary" => {
            t.spell(c, Target::Object(baloth));
            let id = t.field(A, n);
            t.phase(A, Step::Upkeep);
            assert_eq!(t.g.obj(id).counters.values().sum::<i32>(), 1);
        }
        "Incursion Specialist" => {
            let y = hand!("Memnite");
            let z = hand!("Memnite");
            t.cast(y);
            t.cast(z);
            t.check_pt(c, 3, 3);
        }
        "Induced Amnesia" => {
            t.cast(c);
            assert_eq!(t.count(&t.g.player(B).exile, "Swamp"), 1);
            assert_eq!(t.count(&t.g.player(B).exile, "Island"), 1);
            t.held(B, "Forest");
            t.held(B, "Wind Drake");
        }
        "Industrial Advancement" => {
            t.prefer = "Runeclaw Bear";
            t.phase(A, Step::End);
            t.dead(A, "Runeclaw Bear");
            t.field(A, "Wind Drake");
        }
        "Infinite Guideline Station" => {
            t.cast(c);
            let x = t.token("Robot", 2, 2);
            assert!(t.g.obj(x).tapped);
        }
        "Ingenious Infiltrator" => {
            t.hit(c);
            t.held(A, "Forest");
        }
        "Ink-Treader Nephilim" => {
            let x = hand!("Giant Growth");
            t.spell(x, Target::Object(c));
            t.check_pt(bear, 5, 5);
            t.check_pt(baloth, 7, 7);
            t.check_pt(c, 6, 6);
        }
        "Inner Demon" => {
            t.spell(c, Target::Object(bear));
            t.check_pt(bear, 4, 4);
            t.check_pt(baloth, 2, 2);
            t.dead(B, "Wind Drake");
        }
        "Innovative Metatect" => {
            t.hit(bot);
            assert_eq!(t.hand(A), 1);
            assert!(matches!(
                t.g.obj(t.g.player(A).hand[0]).card.name.as_str(),
                "Shock" | "Memnite"
            ));
        }
        "Intruder Alarm" => {
            let x = hand!("Memnite");
            t.hit(bear);
            t.cast(x);
            assert!(!t.g.obj(bear).tapped);
        }
        "Invigorating Boon" => {
            let cycle = hand!("Drannith Healer");
            t.aim = Target::Object(bear);
            t.activate(cycle);
            t.held(A, "Forest");
            t.check_pt(bear, 3, 3);
        }
        "Jackal, Genius Geneticist" => {
            let x = hand!("Elite Vanguard");
            t.cast(x);
            assert_eq!(t.count(&t.g.battlefield, "Elite Vanguard"), 2);
        }
        "Jackknight" => {
            let x = hand!("Memnite");
            t.cast(x);
            t.check_pt(c, 2, 2);
        }
        "Jeskai Ascendancy" => {
            let x = hand!("Shock");
            t.hit(bear);
            t.spell(x, Target::Player(B));
            t.check_pt(bear, 3, 3);
            assert!(!t.g.obj(bear).tapped);
        }
        "Jeskai Elder" => {
            hand!("Mountain");
            t.prefer = "Mountain";
            t.hit(c);
            t.dead(A, "Mountain");
            t.held(A, "Forest");
        }
        "Jiang Yanggu, Never Alone" => {
            t.cast(c);
            let x = t.token("Dog", 3, 3);
            assert_eq!(t.g.obj(x).card.name, "Mowu");
        }
        "Jugan, the Rising Star" => {
            t.aim = Target::Object(bear);
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            t.check_pt(bear, 7, 7);
        }
        "Jurati, Cordial Queen" => {
            let x = hand!("Kalain, Reclusive Painter");
            t.cast(x);
            t.hit(bot);
            t.tokens("Treasure", 2);
        }
        "Justice" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            t.life(38, 38);
        }
        "Juvenile Mist Dragon" => {
            t.aim = Target::Object(baloth);
            t.cast(c);
            assert!(t.g.obj(baloth).tapped);
            t.phase(B, Step::Upkeep);
            assert!(t.g.obj(baloth).tapped);
        }
        "Kagha, Shadow Archdruid" => {
            t.attack(c);
            assert!(t.kw(c, "Deathtouch"));
            t.dead(A, "Forest");
            t.dead(A, "Wind Drake");
        }
        "Kaima, the Fractured Calm" => {
            let x = hand!("Pacifism");
            t.spell(x, Target::Object(baloth));
            t.phase(A, Step::End);
            t.check_pt(c, 4, 4);
        }
        "Kain, Traitorous Dragoon" => {
            t.hit(c);
            assert_eq!(t.g.obj(c).controller, B);
            t.held(A, "Forest");
            t.held(A, "Wind Drake");
        }
        "Kalain, Reclusive Painter" => {
            t.cast(c);
            t.tokens("Treasure", 1);
        }
        "Kambal, Profiteering Mayor" => {
            let x = hand!("Hunted Dragon");
            t.cast(x);
            assert_eq!(t.g.battlefield.iter().filter(|&&id| t.g.obj(id).token && t.g.obj(id).controller == B && t.g.characteristics(id).types.has_subtype("Knight")).count(), 3);
            for x in t.tokens("Knight", 3) {
                t.check_pt(x, 2, 2);
                assert!(t.kw(x, "FirstStrike"));
                assert!(t.g.obj(x).tapped);
            }
        }
        "Kami of Celebration" => {
            let x = field!("Bonesplitter");
            t.equip(x, bear);
            t.attack(bear);
            assert_eq!(t.count(&t.g.player(A).exile, "Forest"), 1);
        }
        "Kangee's Lieutenant" => {
            t.attack(c);
            t.check_pt(c, 2, 2);
        }
        "Karlach, Fury of Avernus" => {
            t.attack(bear);
            assert!(!t.g.obj(bear).tapped && t.kw(bear, "FirstStrike"));
        }
        "Karona, False God" => {
            t.phase(B, Step::Upkeep);
            assert_eq!(t.g.obj(c).controller, B);
        }
        "Karumonix, the Rat King" => {
            add(&mut t, A, Zone::Library, "Ravenous Rats");
            t.cast(c);
            t.held(A, "Ravenous Rats");
        }
        "Kavu Monarch" => {
            let x = hand!("Flametongue Kavu");
            t.cast(x);
            t.check_pt(c, 4, 4);
        }
        "Kederekt Leviathan" => {
            t.cast(c);
            t.held(B, "Rumbling Baloth");
            t.held(B, "Wind Drake");
            t.held(A, "Runeclaw Bear");
            t.field(A, n);
        }
        "Keeper of Keys" => {
            t.cast(c);
            assert_eq!(t.g.monarch(), Some(A));
        }
        "Keruga, the Macrosage" => {
            field!("Hill Giant");
            t.cast(c);
            t.held(A, "Forest");
            assert_eq!(t.hand(A), 1);
        }
        "Kestia, the Cultivator" => {
            t.attack(c);
            t.held(A, "Forest");
        }
        "Khan, Vengeful Heart" => {
            t.prefer = "Memnite";
            t.cast(c);
            t.dead(A, "Memnite");
            t.held(A, "Forest");
            t.held(A, "Wind Drake");
        }
        "Kheru Mind-Eater" => {
            t.hit(c);
            assert_eq!(t.hand(B), 1);
            assert_eq!(t.g.player(B).exile.len(), 1);
        }
        "Kingpin, Wilson Fisk" => {
            let x = hand!("Village Rites");
            t.prefer = "Memnite";
            let a = t.legal(x, |a| matches!(a, Action::Cast { .. }));
            t.run(a);
            t.tokens("Treasure", 2);
        }
        "Kinzu of the Bleak Coven" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(bot));
            t.life(38, 40);
            assert_eq!(t.count(&t.g.player(A).exile, "Memnite"), 1);
            assert_eq!(t.army(A).len(), 1);
        }
        "Kiora, the Rising Tide" => {
            t.cast(c);
            t.dead(A, "Wind Drake");
            t.dead(A, "Forest");
            assert_eq!(t.hand(A), 0);
        }
        "Kirri, Talented Sprout" => {
            grave!("Mountain");
            t.phase(A, Step::Main2);
            t.held(A, "Mountain");
        }
        "Kitesail Skirmisher" => {
            t.aim = Target::Object(bear);
            t.attack_group(&[c, bear]);
            assert!(t.kw(bear, "Flying"));
        }
        "Knight-Errant of Eos" => {
            t.cast(c);
            t.held(A, "Memnite");
        }
        "Knightfisher" => {
            let x = hand!("Storm Crow");
            t.cast(x);
            t.token("Fish", 1, 1);
        }
        "Koll, the Forgemaster" => {
            let kill = hand!("Murder");
            let x = field!("Bonesplitter");
            t.equip(x, bear);
            t.spell(kill, Target::Object(bear));
            t.held(A, "Runeclaw Bear");
        }
        "Koma, World-Eater" => {
            t.hit(c);
            for x in t.tokens("Serpent", 4) {
                t.check_pt(x, 3, 3);
            }
        }
        "Korvold, Fae-Cursed King" => {
            t.prefer = "Memnite";
            t.cast(c);
            let id = t.field(A, n);
            t.dead(A, "Memnite");
            t.check_pt(id, 5, 5);
            t.held(A, "Forest");
        }
        "Korvold, Gleeful Glutton" => {
            t.hit(c);
            t.check_pt(c, 5, 5);
            t.held(A, "Forest");
        }
        "Kotori, Pilot Prodigy" => {
            t.phase(A, Step::BeginCombat);
            assert!(t.kw(bot, "Lifelink") && t.kw(bot, "Vigilance"));
        }
        "Kozilek's Unsealing" => {
            let x = hand!("Hill Giant");
            t.cast(x);
            for y in t.tokens("Spawn", 2) {
                t.check_pt(y, 0, 1);
            }
        }
        "Kragma Warcaller" => {
            t.attack(c);
            t.check_pt(c, 4, 3);
        }
        "Krovikan Whispers" => {
            let kill = hand!("Murder");
            t.spell(c, Target::Object(baloth));
            t.phase(A, Step::Upkeep);
            t.life(40, 40);
            t.spell(kill, Target::Object(baloth));
            t.life(38, 40);
        }
        "Lattice Library" => {
            t.cast_x(c, 3);
            t.token("Fractal", 3, 3);
        }
        "Layla Hassan" => {
            grave!("Bonesplitter");
            t.prefer = "Bonesplitter";
            t.cast(c);
            t.held(A, "Bonesplitter");
        }
        "Leatherhead, Swamp Stalker" => {
            t.cast(c);
            let id = t.field(A, n);
            t.aim = Target::Object(enemy);
            t.next();
            t.hit(id);
            t.dead(B, "Memnite");
        }
        "Legate Lanius, Caesar's Ace" => {
            t.cast(c);
            let id = t.field(A, n);
            t.check_pt(id, 3, 3);
            assert_eq!(t.g.player(B).graveyard.len(), 2);
        }
        "Legion Warboss" => {
            t.phase(A, Step::BeginCombat);
            let x = t.token("Goblin", 1, 1);
            assert!(t.kw(x, "Haste"));
        }
        "Legion of Clay" => {
            let x = hand!("Memnite");
            t.cast(x);
            t.check_pt(bear, 3, 3);
        }
        "Leviathan" => {
            t.cast(c);
            let id = t.field(A, n);
            assert!(t.g.obj(id).tapped);
            t.phase(A, Step::Upkeep);
            assert!(!t.g.obj(id).tapped);
            assert_eq!(t.count(&t.g.player(A).graveyard, "Island"), 2);
        }
        "Ley Line" => {
            t.aim = Target::Object(baloth);
            t.phase(B, Step::Upkeep);
            t.check_pt(baloth, 5, 5);
        }
        "Liberator, Urza's Battlethopter" => {
            let x = hand!("Runeclaw Bear");
            t.cast(x);
            t.check_pt(c, 2, 3);
        }
        "Lichenthrope" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(c));
            t.check_pt(c, 3, 3);
            t.phase(A, Step::Upkeep);
            t.check_pt(c, 4, 4);
        }
        "Liesa, Forgotten Archangel" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(bot));
            t.phase(A, Step::End);
            t.held(A, "Memnite");
        }
        "Lifeline" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(bot));
            t.phase(A, Step::End);
            assert!(t.field(A, "Memnite") != bot);
        }
        "Light-Paws, Emperor's Voice" => {
            add(&mut t, A, Zone::Library, "Rancor");
            t.aim = Target::Object(bear);
            let y = hand!("Pacifism");
            t.spell(y, Target::Object(baloth));
            t.field(A, "Rancor");
        }
        "Lightning Rift" => {
            let cycle = hand!("Drannith Healer");
            t.activate(cycle);
            t.held(A, "Forest");
            t.life(40, 38);
        }
        "Living Artifact" => {
            let x = hand!("Shock");
            t.spell(c, Target::Object(bot));
            let id = t.field(A, n);
            t.spell(x, Target::Player(A));
            assert_eq!(t.g.obj(id).counters.values().sum::<i32>(), 2);
        }
        "Living Brain, Mechanical Marvel" => {
            t.phase(A, Step::BeginCombat);
            t.check_pt(bot, 3, 3);
        }
        "Lizard, Connors's Curse" => {
            t.aim = Target::Object(drake);
            t.cast(c);
            t.check_pt(drake, 4, 4);
            assert!(t.g.characteristics(drake).types.has_subtype("Lizard"));
            assert!(!t.kw(drake, "Flying"));
        }
        "Loafing Giant" => {
            t.hit(c);
            t.dead(A, "Forest");
            t.life(40, 40);
        }
        "Locke, Treasure Hunter" => {
            t.attack(c);
            t.dead(A, "Forest");
            t.dead(B, "Forest");
            t.tokens("Treasure", 1);
            assert!(!t.g.can_block(baloth, c));
            assert!(t.g.can_block(drake, c));
        }
        "Loki, God of Mischief" => {
            t.aim = Target::Object(bear);
            let x = hand!("Fire Nation Salvagers");
            t.cast(x);
            t.held(A, "Forest");
        }
        "Lorehold, the Historian" => {
            hand!("Mountain");
            t.phase(B, Step::Upkeep);
            t.dead(A, "Mountain");
            t.held(A, "Forest");
        }
        "Lorthos, the Tidemaker" => {
            t.aim = Target::Object(baloth);
            t.attack(c);
            assert!(t.g.obj(baloth).tapped);
            t.phase(B, Step::Upkeep);
            assert!(t.g.obj(baloth).tapped);
        }
        "Losheel, Clockwork Scholar" => {
            let x = hand!("Memnite");
            t.cast(x);
            t.held(A, "Forest");
        }
        "Lost Monarch of Ifnir" => {
            t.prefer = "Wind Drake";
            t.hit(c);
            t.held(A, "Wind Drake");
            assert_eq!(t.g.player(A).library.len(), 22);
        }
        "Lost in the Maze" => {
            t.flash_window(c);
            t.aim = Target::Object(baloth);
            t.cast_x(c, 1);
            assert!(t.g.obj(baloth).tapped);
            assert_eq!(t.g.obj(baloth).counters.values().sum::<i32>(), 1);
        }
        "Love on the Battlefield" => {
            t.attack_group(&[bear, bot]);
            t.held(A, "Forest");
            assert!(t.kw(bear, "FirstStrike") && t.kw(bot, "FirstStrike"));
        }
        "Lozhan, Dragons' Legacy" => {
            let x = hand!("Shivan Dragon");
            t.cast(x);
            t.life(40, 34);
        }
        "Ludevic, Necro-Alchemist" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            t.phase(A, Step::End);
            t.held(A, "Forest");
        }
        "Lukamina, Moon Druid" => {
            t.cast(c);
            assert_eq!(t.hand(A), 1);
            assert!(matches!(
                t.g.obj(t.g.player(A).hand[0]).card.name.as_str(),
                "Forest" | "Plains"
            ));
        }
        "Lulu, Loyal Hollyphant" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(bot));
            t.hit(bear);
            t.phase(A, Step::End);
            t.check_pt(bear, 3, 3);
        }
        "Luminous Broodmoth" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(bot));
            let x = t.field(A, "Memnite");
            assert!(x != bot && t.kw(x, "Flying"));
        }
        "Lurking Skirge" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(enemy));
            t.check_pt(c, 3, 2);
            assert!(t.kw(c, "Flying"));
        }
        "Lutri, the Spellchaser" => {
            let x = hand!("Shock");
            t.submit(Action::cast(x, vec![Target::Player(B)]));
            t.cast(c);
            t.life(40, 36);
        }
        "Luxurious Locomotive" => {
            t.activate(c);
            t.attack(c);
            t.tokens("Treasure", 1);
        }
        "Mabel, Heir to Cragflame" => {
            t.cast(c);
            assert_eq!(t.army(A).len(), 1);
            t.field(A, "Cragflame");
        }
        "Maga, Traitor to Mortals" => {
            t.cast_x(c, 3);
            let id = t.field(A, n);
            t.check_pt(id, 3, 3);
            t.life(40, 37);
        }
        "Magmablood Archaic" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            t.check_pt(bear, 3, 2);
            t.check_pt(bot, 2, 1);
        }
        "Magmatic Scorchwing" => {
            t.cast(c);
            t.life(40, 37);
        }
        "Magnus the Red" => {
            t.hit(c);
            t.token("Spawn", 3, 3);
        }
        "Magus of the Abyss" => {
            t.aim = Target::Object(baloth);
            t.phase(B, Step::Upkeep);
            t.dead(B, "Rumbling Baloth");
        }
        "Malignant Growth" => {
            t.phase(A, Step::Upkeep);
            assert_eq!(t.g.obj(c).counters.values().sum::<i32>(), 2);
        }
        "Manor Guardian" => {
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.hand(B), 3);
        }
        "Mantle of the Ancients" => {
            grave!("Bonesplitter");
            t.spell(c, Target::Object(bear));
            let x = t.field(A, "Bonesplitter");
            assert_eq!(t.g.obj(x).attached_to, Some(bear));
            t.check_pt(bear, 6, 4);
        }
        "Maralen of the Mornsong" => {
            t.phase(B, Step::Main1);
            t.life(40, 37);
            assert_eq!(t.hand(B), 3);
        }
        "Marauding Raptor" => {
            let x = hand!("Elite Vanguard");
            t.cast(x);
            t.dead(A, "Elite Vanguard");
        }
        "Martyr's Bond" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(bot));
            assert_eq!(t.g.player(B).graveyard.len(), 2);
        }
        "Mask of Immolation" => {
            t.cast(c);
            let x = t.token("Elemental", 1, 1);
            let id = t.field(A, n);
            assert_eq!(t.g.obj(id).attached_to, Some(x));
        }
        "Mask of the Schemer" => {
            t.equip(c, bear);
            t.hit(bear);
            t.check_pt(bear, 3, 3);
            t.dead(A, "Forest");
            t.dead(A, "Wind Drake");
        }
        "Masked Vandal" => {
            t.aim = Target::Object(enemy);
            t.cast(c);
            assert_eq!(t.count(&t.g.player(A).exile, "Walking Corpse"), 1);
            assert_eq!(t.count(&t.g.player(B).exile, "Memnite"), 1);
        }
        "Mass of Mysteries" => {
            let x = field!("Fire Elemental");
            t.phase(A, Step::BeginCombat);
            assert!(t.kw(x, "Myriad"));
        }
        "Master of Waves" => {
            t.cast(c);
            t.token("Elemental", 2, 1);
        }
        "Meanders Guide" => {
            let x = field!("Merfolk of the Pearl Trident");
            t.attack(c);
            assert!(t.g.obj(x).tapped);
            t.field(A, "Walking Corpse");
        }
        "Merchant Raiders" => {
            t.aim = Target::Object(baloth);
            let x = hand!("Siren Stormtamer");
            t.cast(x);
            assert!(t.g.obj(baloth).tapped);
            t.phase(B, Step::Upkeep);
            assert!(t.g.obj(baloth).tapped);
        }
        "Merry, Esquire of Rohan" => {
            let x = field!("Isamaru, Hound of Konda");
            t.attack_group(&[c, x]);
            t.held(A, "Forest");
        }
        "Mesmerizing Benthid" => {
            t.cast(c);
            for x in t.tokens("Illusion", 2) {
                t.check_pt(x, 0, 2);
            }
        }
        "Miasma Demon" => {
            hand!("Mountain");
            t.aim = Target::Object(baloth);
            t.cast(c);
            t.dead(A, "Mountain");
            t.check_pt(baloth, 2, 2);
        }
        "Mind Carver" => {
            t.aim = Target::Object(bear);
            t.cast(c);
            let id = t.field(A, n);
            assert_eq!(t.g.obj(id).attached_to, Some(bear));
            t.check_pt(bear, 3, 2);
        }
        "Mindstorm Crown" => {
            t.phase(A, Step::Upkeep);
            t.held(A, "Forest");
        }
        "Minn, Wily Illusionist" => {
            let x = hand!("Divination");
            t.cast(x);
            t.token("Illusion", 1, 1);
        }
        "Miriam, Herd Whisperer" => {
            let x = field!("Bridled Bighorn");
            let v = t.g.card_view(x);
            t.attack(x);
            t.check_pt(x, v.power.unwrap() + 1, v.toughness.unwrap() + 1);
        }
        "Mirko Vosk, Mind Drinker" => {
            t.hit(c);
            assert_eq!(t.g.player(B).library.len(), 15);
            assert_eq!(t.g.player(B).graveyard.len(), 11);
        }
        "Mirror Mockery" => {
            t.spell(c, Target::Object(bear));
            t.attack(bear);
            t.token("Bear", 2, 2);
            t.phase(A, Step::Main2);
            assert!(t.army(A).is_empty());
        }
        "Mirror of Life Trapping" => {
            let x = hand!("Hill Giant");
            t.cast(x);
            assert_eq!(t.count(&t.g.player(A).exile, "Hill Giant"), 1);
        }
        "Mishra's War Machine" => {
            t.phase(A, Step::Upkeep);
            t.life(37, 40);
            assert!(t.g.obj(c).tapped);
        }
        "Mistway Spy" => {
            t.turn_up(c);
            t.hit(bear);
            t.tokens("Clue", 1);
        }
        "Mole Man, Moloid Master" => {
            let x = hand!("Forest");
            t.play(x);
            t.token("Minion", 1, 1);
        }
        "Molten Man, Inferno Incarnate" => {
            add(&mut t, A, Zone::Library, "Mountain");
            t.cast(c);
            let id = t.field(A, n);
            t.check_pt(id, 7, 7);
            assert_eq!(t.count(&t.g.battlefield, "Mountain"), 7);
        }
        "Momentum" => {
            t.spell(c, Target::Object(bear));
            t.phase(A, Step::Upkeep);
            t.check_pt(bear, 3, 3);
        }
        "Momentum Rumbler" => {
            t.attack(c);
            assert!(t.kw(c, "FirstStrike"));
            assert_eq!(t.g.obj(c).counters.values().sum::<i32>(), 1);
        }
        "Momir Vig, Simic Visionary" => {
            t.prefer = "Wind Drake";
            let x = hand!("Runeclaw Bear");
            t.cast(x);
            assert_eq!(
                t.g.obj(*t.g.player(A).library.last().unwrap()).card.name,
                "Wind Drake"
            );
        }
        "Moon-Circuit Hacker" => {
            hand!("Mountain");
            t.prefer = "Mountain";
            t.hit(c);
            t.dead(A, "Mountain");
            t.held(A, "Forest");
        }
        "Moorland Rescuer" => {
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            t.field(A, "Walking Corpse");
        }
        "Morlun, Devourer of Spiders" => {
            t.cast_x(c, 3);
            let id = t.field(A, n);
            t.check_pt(id, 5, 4);
            t.life(43, 37);
        }
        "Mornsong Aria" => {
            t.phase(B, Step::Main1);
            t.life(40, 37);
            assert_eq!(t.hand(B), 3);
        }
        "Mortal Obstinacy" => {
            let x = field!("Glorious Anthem");
            t.aim = Target::Object(x);
            t.spell(c, Target::Object(bear));
            t.hit(bear);
            t.dead(A, n);
            t.dead(A, "Glorious Anthem");
        }
        "Mr. Foxglove" => {
            t.attack(c);
            t.held(A, "Forest");
            t.held(A, "Wind Drake");
        }
        "Ms. Bumbleflower" => {
            t.aim = Target::Object(bear);
            let x = hand!("Memnite");
            t.cast(x);
            t.held(B, "Forest");
            t.check_pt(bear, 3, 3);
            assert!(t.kw(bear, "Flying"));
        }
        "Ms. Marvel, Elastic Ally" => {
            t.aim = Target::Object(bear);
            t.cast(c);
            t.check_pt(bear, 4, 2);
        }
        "Muck Drubb" => {
            let x = hand!("Shock");
            t.submit(Action::cast(x, vec![Target::Object(bear)]));
            t.cast(c);
            let id = t.field(A, n);
            assert_eq!(t.g.obj(id).damage, 2);
            t.check_pt(bear, 2, 2);
        }
        "Mudbutton Cursetosser" => {
            t.aim = Target::Object(drake);
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            t.dead(B, "Wind Drake");
        }
        "Murasa Ranger" => {
            let x = hand!("Forest");
            t.play(x);
            t.check_pt(c, 5, 5);
        }
        "Murasa Sproutling" => {
            grave!("Burst Lightning");
            let a = t.legal(c, |a| matches!(a,Action::Cast{choices,..}if choices.kicked));
            t.run(a);
            t.held(A, "Burst Lightning");
        }
        "Murder of Crows" => {
            hand!("Mountain");
            t.prefer = "Mountain";
            let x = hand!("Shock");
            t.spell(x, Target::Object(bot));
            t.held(A, "Forest");
            t.dead(A, "Mountain");
        }
        "Muse Seeker" => {
            hand!("Mountain");
            t.prefer = "Mountain";
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            t.dead(A, "Mountain");
            t.held(A, "Forest");
        }
        "Muster the Departed" => {
            t.cast(c);
            let x = t.token("Spirit", 1, 1);
            assert!(t.kw(x, "Flying"));
        }
        "Muxus, Goblin Grandee" => {
            add(&mut t, A, Zone::Library, "Goblin Piker");
            t.cast(c);
            t.field(A, "Goblin Piker");
        }
        "Mysterio, Master of Illusion" => {
            t.cast(c);
            t.token("Illusion", 3, 3);
        }
        "Mystic Sanctuary" => {
            t.play(c);
            assert_eq!(
                t.g.obj(*t.g.player(A).library.last().unwrap()).card.name,
                "Shock"
            );
            assert_eq!(t.g.player(A).graveyard.len(), 1);
        }
        "Mythweaver Poq" => {
            let x = hand!("Forest");
            t.play(x);
            assert_eq!(t.count(&t.g.battlefield, "Forest"), 8);
        }
        "Nadier, Agent of the Duskenel" => {
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            for x in t.tokens("Elf", 3) {
                t.check_pt(x, 1, 1);
            }
        }
        "Namor the Sub-Mariner" => {
            let x = hand!("Divination");
            t.cast(x);
            t.token("Merfolk", 1, 1);
        }
        "Namor, Atlantean King" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            t.token("Merfolk", 1, 1);
        }
        "Naru Meha, Master Wizard" => {
            let x = hand!("Shock");
            t.submit(Action::cast(x, vec![Target::Player(B)]));
            t.cast(c);
            t.life(40, 36);
        }
        "Neheb, Dreadhorde Champion" => {
            hand!("Mountain");
            t.hit(c);
            t.dead(A, "Mountain");
            t.held(A, "Forest");
        }
        "Neheb, the Worthy" => {
            hand!("Mountain");
            t.hit(c);
            t.dead(A, "Mountain");
            assert_eq!(t.hand(B), 1);
        }
        "Neriv, Crackling Vanguard" => {
            t.cast(c);
            for x in t.tokens("Goblin", 2) {
                t.check_pt(x, 1, 1);
            }
            let x = t.field(A, n);
            t.next();
            t.attack(x);
            assert_eq!(t.g.player(A).exile.len(), 1);
            assert_eq!(t.count(&t.g.player(A).exile, "Wind Drake"), 1);
        }
        "Neyam Shai Murad" => {
            t.hit(c);
            t.held(B, "Runeclaw Bear");
            t.field(A, "Walking Corpse");
        }
        "Nick Valentine, Private Eye" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(bot));
            t.tokens("Clue", 1);
            assert!(!t.g.can_block(baloth, c));
            assert!(t.g.can_block(enemy, c));
        }
        "Nightshade Assassin" => {
            hand!("Walking Corpse");
            t.aim = Target::Object(baloth);
            t.cast(c);
            t.check_pt(baloth, 3, 3);
        }
        "Nikara, Lair Scavenger" => {
            let kill = hand!("Murder");
            let x = hand!("Travel Preparations");
            t.spell(x, Target::Object(bear));
            t.spell(kill, Target::Object(bear));
            t.held(A, "Forest");
            t.life(39, 40);
        }
        "Nissa, Leyline Tamer" => {
            let x = hand!("Forest");
            t.play(x);
            t.held(A, "Forest");
            t.field(A, "Wind Drake");
        }
        "Noggle Hedge-Mage" => {
            t.cast(c);
            t.life(40, 38);
            assert!(
                t.g.battlefield
                    .iter()
                    .filter(|&&id| t.g.obj(id).tapped)
                    .count()
                    >= 2
            );
        }
        "Null Summoner" => {
            add(&mut t, B, Zone::Hand, "Shock");
            t.cast(c);
            assert_eq!(t.count(&t.g.player(B).exile, "Shock"), 1);
        }
        "Nullstone Gargoyle" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            t.life(40, 40);
            assert_eq!(t.count(&t.g.player(A).graveyard, "Shock"), 2);
        }
        "Nurgle's Rot" => {
            let kill = hand!("Murder");
            t.spell(c, Target::Object(baloth));
            t.spell(kill, Target::Object(baloth));
            t.held(A, n);
            t.token("Demon", 1, 3);
        }
        "Nurturing Presence" => {
            t.spell(c, Target::Object(bear));
            let x = t.token("Spirit", 1, 1);
            assert!(t.kw(x, "Flying"));
            t.check_pt(bear, 3, 3);
        }
        "Nykthos Paragon" => {
            let x = hand!("Revitalize");
            t.cast(x);
            t.check_pt(bear, 5, 5);
            t.check_pt(bot, 4, 4);
        }
        "Nyla, Shirshu Sleuth" => {
            t.cast(c);
            assert_eq!(t.count(&t.g.player(A).exile, "Walking Corpse"), 1);
            t.life(38, 40);
            t.tokens("Clue", 2);
        }
        "Oath of Gideon" => {
            t.cast(c);
            for x in t.tokens("Ally", 2) {
                t.check_pt(x, 1, 1);
            }
        }
        "Oberth-Class Starship" => {
            t.cast(c);
            t.held(A, "Plains");
        }
        "Offender at Large" => {
            t.aim = Target::Object(bear);
            t.cast(c);
            t.check_pt(bear, 4, 2);
        }
        "Offspring's Revenge" => {
            t.phase(A, Step::BeginCombat);
            let x = t.token("Zombie", 1, 1);
            assert!(t.kw(x, "Haste"));
            assert_eq!(t.count(&t.g.player(A).exile, "Walking Corpse"), 1);
        }
        "Ogre Slumlord" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(bot));
            t.token("Rat", 1, 1);
        }
        "One Thousand Lashes" => {
            t.spell(c, Target::Object(baloth));
            t.phase(B, Step::Upkeep);
            t.life(40, 39);
        }
        "Opal Caryatid" => {
            let x = add(&mut t, B, Zone::Hand, "Memnite");
            t.phase(B, Step::Main1);
            t.cast(x);
            t.check_pt(c, 2, 2);
        }
        "Opal Champion" => {
            let x = add(&mut t, B, Zone::Hand, "Memnite");
            t.phase(B, Step::Main1);
            t.cast(x);
            t.check_pt(c, 3, 3);
        }
        "Opal Gargoyle" => {
            let x = add(&mut t, B, Zone::Hand, "Memnite");
            t.phase(B, Step::Main1);
            t.cast(x);
            t.check_pt(c, 2, 2);
        }
        "Orah, Skyclave Hierophant" => {
            grave!("Drannith Healer");
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            t.field(A, "Drannith Healer");
        }
        "Orcus, Prince of Undeath" => {
            t.cast_x(c, 1);
            t.check_pt(baloth, 3, 3);
            t.life(39, 40);
            t.dead(A, "Memnite");
        }
        "Orysa, Tide Choreographer" => {
            t.cast(c);
            t.held(A, "Forest");
            t.held(A, "Wind Drake");
        }
        "Oskar, Rubbish Reclaimer" => {
            hand!("Memnite");
            let x = hand!("Fanatic of the Harrowing");
            t.cast(x);
            assert_eq!(t.count(&t.g.battlefield, "Memnite"), 3);
        }
        "Outlaw Stitcher" => {
            let x = hand!("Memnite");
            t.cast(x);
            t.cast(c);
            t.token("Zombie", 4, 4);
        }
        "Overlord of the Balemurk" => {
            t.prefer = "Wind Drake";
            t.cast(c);
            t.held(A, "Wind Drake");
            assert_eq!(t.g.player(A).library.len(), 21);
            assert_eq!(t.g.player(A).graveyard.len(), 5);
        }
        "Overlord of the Hauntwoods" => {
            t.cast(c);
            let x = t.field(A, "Everywhere");
            assert!(t.g.obj(x).tapped && t.g.obj(x).token);
        }
        "Overlord of the Mistmoors" => {
            t.cast(c);
            for x in t.tokens("Insect", 2) {
                t.check_pt(x, 2, 1);
                assert!(t.kw(x, "Flying"));
            }
        }
        "Ovika, Enigma Goliath" => {
            let x = hand!("Divination");
            t.cast(x);
            for y in t.tokens("Goblin", 3) {
                t.check_pt(y, 1, 1);
                assert!(t.kw(y, "Haste"));
            }
        }
        "Owlbear Cub" => {
            for _ in 0..7 {
                add(&mut t, B, Zone::Battlefield, "Island");
            }
            t.prefer = "Wind Drake";
            t.attack(c);
            let x = t.field(A, "Wind Drake");
            assert!(t.g.obj(x).tapped);
        }
        "Ox Drover" => {
            t.cast(c);
            assert_eq!(t.army(B).len(), 1);
            t.check_pt(t.army(B)[0], 2, 4);
            t.held(A, "Forest");
            let x = t.field(A, n);
            t.next();
            t.attack(x);
            assert_eq!(t.army(B).len(), 2);
            for id in t.army(B) {
                assert!(!t.g.can_block(id, x));
            }
            assert!(t.g.can_block(baloth, x));
            t.held(A, "Shock");
        }
        "Ox of Agonas" => {
            hand!("Mountain");
            t.cast(c);
            t.dead(A, "Mountain");
            t.held(A, "Forest");
            t.held(A, "Wind Drake");
            t.held(A, "Shock");
        }
        "Palace Jailer" => {
            t.aim = Target::Object(baloth);
            t.cast(c);
            assert_eq!(t.g.monarch(), Some(A));
            assert_eq!(t.count(&t.g.player(B).exile, "Rumbling Baloth"), 1);
        }
        "Palantír of Orthanc" => {
            t.phase(A, Step::End);
            assert_eq!(t.g.obj(c).counters.values().sum::<i32>(), 1);
        }
        "Pandemonium" => {
            let x = hand!("Runeclaw Bear");
            t.cast(x);
            t.life(40, 38);
        }
        "Paralyze" => {
            t.spell(c, Target::Object(baloth));
            assert!(t.g.obj(baloth).tapped);
            t.phase(B, Step::Upkeep);
            assert!(t.g.obj(baloth).tapped);
        }
        "Patagia Viper" => {
            t.cast(c);
            for x in t.tokens("Snake", 2) {
                t.check_pt(x, 1, 1);
            }
            t.dead(A, n);
        }
        "Path of Annihilation" => {
            t.cast(c);
            for x in t.tokens("Spawn", 2) {
                t.check_pt(x, 0, 1);
            }
        }
        "Patron of the Nezumi" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(enemy));
            t.life(40, 39);
        }
        "Persistent Constrictor" => {
            t.aim = Target::Object(baloth);
            t.phase(B, Step::Upkeep);
            t.life(40, 39);
            t.check_pt(baloth, 3, 3);
        }
        "Phlage, Titan of Fire's Fury" => {
            for _ in 0..3 {
                grave!("Island");
            }
            t.cast(c);
            t.dead(A, n);
            t.life(43, 37);
            let id = *t.g.player(A).graveyard.last().unwrap();
            assert_eq!(t.g.obj(id).card.name, n);
            let a = t.legal(id, |a| matches!(a, Action::Cast { .. }));
            t.run(a);
            t.life(46, 34);
            let x = t.field(A, n);
            t.next();
            t.attack(x);
            t.life(49, 31);
        }
        "Phoenix Chick" => {
            let x = field!("Hill Giant");
            t.attack_group(&[x, bear, bot]);
            let id = t.field(A, n);
            t.check_pt(id, 2, 2);
            assert!(t.g.obj(id).tapped);
        }
        "Phylath, World Sculptor" => {
            t.cast(c);
            for x in t.tokens("Plant", 36) {
                t.check_pt(x, 0, 1);
            }
        }
        "Phyrexian Tyranny" => {
            t.phase(B, Step::Main1);
            t.life(40, 38);
        }
        "Pitiless Vizier" => {
            let cycle = hand!("Drannith Healer");
            t.aim = Target::Object(bear);
            t.activate(cycle);
            t.held(A, "Forest");
            assert!(t.kw(c, "Indestructible"));
        }
        "Ponyback Brigade" => {
            t.cast(c);
            for x in t.tokens("Goblin", 3) {
                t.check_pt(x, 1, 1);
            }
        }
        "Possibility Technician" => {
            t.cast(c);
            assert_eq!(t.count(&t.g.player(A).exile, "Forest"), 1);
            assert!(t.granted(A, t.g.player(A).exile[0]));
        }
        "Prickly Marmoset" => {
            let cycle = hand!("Drannith Healer");
            t.aim = Target::Object(bear);
            t.activate(cycle);
            t.held(A, "Forest");
            t.check_pt(c, 4, 3);
        }
        "Proteus Machine" => {
            t.prefer = "Bear";
            let x = t.turn_up(c);
            assert!(t.g.characteristics(x).types.has_subtype("Bear"));
        }
        "Providence of Night" => {
            let x = hand!("Kitchen Finks");
            t.cast(x);
            assert_eq!(t.count(&t.g.battlefield, "Kitchen Finks"), 2);
        }
        "Psemilla, Meletian Poet" => {
            let x = hand!("Glorious Anthem");
            t.cast(x);
            t.token("Nymph", 3, 3);
        }
        "Psychomancer" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(bot));
            t.life(41, 39);
        }
        "Puca's Covenant" => {
            grave!("Bonesplitter");
            let kill = hand!("Murder");
            let x = hand!("Travel Preparations");
            t.spell(x, Target::Object(bear));
            t.spell(kill, Target::Object(bear));
            t.held(A, "Bonesplitter");
        }
        "Pure Reflection" => {
            let x = hand!("Runeclaw Bear");
            t.cast(x);
            t.token("Reflection", 2, 2);
        }
        "Purging Scythe" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(bot));
            t.phase(A, Step::Upkeep);
            t.dead(B, "Memnite");
        }
        "Putrefaction" => {
            hand!("Mountain");
            let x = hand!("Runeclaw Bear");
            t.cast(x);
            t.dead(A, "Mountain");
        }
        "Putrid Hexhag" => {
            let kill = hand!("Murder");
            t.aim = Target::Object(baloth);
            let x = hand!("Travel Preparations");
            t.spell(x, Target::Object(c));
            t.spell(kill, Target::Object(baloth));
            t.life(40, 38);
        }
        "Quakebringer" => {
            t.phase(A, Step::Upkeep);
            t.life(40, 38);
        }
        "Quarantine Field" => {
            t.aim = Target::Object(baloth);
            t.cast_x(c, 1);
            assert_eq!(t.count(&t.g.player(B).exile, "Rumbling Baloth"), 1);
        }
        "Quark, Humble Proprietor" => {
            t.phase(B, Step::Upkeep);
            t.tokens("Treasure", 1);
            t.phase(A, Step::Upkeep);
            t.tokens("Treasure", 2);
        }
        "Quartzwood Crasher" => {
            t.hit(c);
            let x = t.token("Dinosaur", 6, 6);
            assert!(t.kw(x, "Trample"));
        }
        "Queen Marchesa" => {
            t.cast(c);
            assert_eq!(t.g.monarch(), Some(A));
        }
        "Quest for the Goblin Lord" => {
            let x = hand!("Goblin Piker");
            t.cast(x);
            assert_eq!(t.g.obj(c).counters.values().sum::<i32>(), 1);
        }
        "Quicksmith Spy" => {
            t.aim = Target::Object(bot);
            t.cast(c);
            t.activate(bot);
            t.held(A, "Forest");
            assert!(t.g.obj(bot).tapped);
        }
        "Radioactive Man" => {
            t.hit(c);
            t.life(40, 18);
        }
        "Raffine, Scheming Seer" => {
            hand!("Murder");
            t.prefer = "Murder";
            t.attack(bear);
            t.dead(A, "Murder");
            t.held(A, "Forest");
            t.check_pt(bear, 3, 3);
        }
        "Raiders' Spoils" => {
            let x = field!("Goblin Piker");
            t.hit(x);
            t.life(39, 37);
            t.held(A, "Forest");
        }
        "Rain of Riches" => {
            t.cast(c);
            t.tokens("Treasure", 2);
        }
        "Rakish Scoundrel" => {
            t.aim = Target::Object(bear);
            t.cast(c);
            assert!(t.kw(bear, "Indestructible"));
        }
        "Rampaging Yao Guai" => {
            t.aim = Target::Object(enemy);
            t.cast_x(c, 2);
            t.dead(B, "Memnite");
        }
        "Rampant Frogantua" => {
            t.hit(c);
            assert_eq!(t.count(&t.g.battlefield, "Forest"), 7);
            assert_eq!(t.g.player(A).library.len(), 22);
        }
        "Rampart Architect" => {
            t.cast(c);
            let x = t.token("Wall", 1, 3);
            assert!(t.kw(x, "Defender"));
        }
        "Rankle, Pitiless Trickster" => {
            hand!("Mountain");
            t.cast(c);
            t.life(39, 40);
            t.dead(A, "Mountain");
            assert_eq!(t.hand(B), 1);
            assert_eq!(t.g.player(B).graveyard.len(), 3);
        }
        "Raphael, Most Attitude" => {
            let x = hand!("Runeclaw Bear");
            t.cast(x);
            assert_eq!(t.count(&t.g.player(A).exile, "Forest"), 1);
        }
        "Raphael, Tag Team Tough" => {
            t.attack(c);
            t.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.life(40, 35);
            assert_eq!(t.g.active, A);
            assert!(!t.g.obj(c).tapped);
        }
        "Rashmi, Eternities Crafter" => {
            add(&mut t, A, Zone::Library, "Wind Drake");
            let x = hand!("Hill Giant");
            t.cast(x);
            t.field(A, "Wind Drake");
        }
        "Rassilon, the War President" => {
            t.phase(A, Step::Upkeep);
            t.life(38, 40);
            assert_eq!(t.count(&t.g.player(A).exile, "Forest"), 1);
        }
        "Ravenous Necrotitan" => {
            t.prefer = "Memnite";
            t.cast(c);
            t.dead(A, "Memnite");
            t.field(A, n);
        }
        "Ravenous Vampire" => {
            t.prefer = "Runeclaw Bear";
            t.phase(A, Step::Upkeep);
            t.dead(A, "Runeclaw Bear");
            t.check_pt(c, 4, 4);
        }
        "Ray of Frost" => {
            let x = field!("Goblin Piker");
            t.spell(c, Target::Object(x));
            assert!(t.g.obj(x).tapped);
        }
        "Reckless Detective" => {
            t.attack(c);
            t.dead(A, "Memnite");
            t.held(A, "Forest");
            t.check_pt(c, 2, 3);
        }
        "Recon Craft Theta" => {
            t.cast(c);
            t.token("Alien", 1, 1);
        }
        "Redemption Choir" => {
            field!("Hill Giant");
            t.cast(c);
            t.field(A, "Walking Corpse");
        }
        "Reflective Rimekin" => {
            let x = hand!("Shock");
            t.cast(c);
            t.spell(x, Target::Player(B));
            t.life(40, 36);
        }
        "Reg Barclay, Fidgety Fantasist" => {
            t.aim = Target::Object(bear);
            let x = hand!("Divination");
            t.cast(x);
            let y = t.token("Bear", 2, 2);
            assert!(t.kw(y, "Haste"));
            t.phase(A, Step::End);
            assert!(t.army(A).is_empty());
        }
        "Regna, the Redeemer" => {
            let x = hand!("Revitalize");
            t.cast(x);
            t.phase(A, Step::End);
            t.tokens("Warrior", 2);
        }
        "Relic Robber" => {
            t.hit(c);
            assert_eq!(t.army(B).len(), 1);
            t.check_pt(t.army(B)[0], 0, 1);
        }
        "Renegade Silent" => {
            t.aim = Target::Object(baloth);
            t.phase(A, Step::End);
            assert_eq!(t.g.obj(c).counters.values().sum::<i32>(), 1);
            assert!(t.g.is_phased_out(c));
            t.phase(B, Step::Main1);
            assert!(t.g.must_attack(baloth));
        }
        "Reptilian Reflection" => {
            let cycle = hand!("Drannith Healer");
            t.aim = Target::Object(bear);
            t.activate(cycle);
            t.held(A, "Forest");
            t.check_pt(c, 5, 4);
            assert!(t.kw(c, "Trample") && t.kw(c, "Haste"));
        }
        "Rescue Retriever" => {
            let x = field!("Elite Vanguard");
            t.cast(c);
            t.check_pt(x, 3, 2);
            t.check_pt(bear, 2, 2);
        }
        "Rescue Skiff" => {
            t.cast(c);
            t.field(A, "Walking Corpse");
        }
        "Rescue, Pepper Potts" => {
            t.aim = Target::Object(bear);
            t.cast(c);
            t.held(A, "Runeclaw Bear");
        }
        "Rev, Tithe Extractor" => {
            t.aim = Target::Object(bear);
            t.hit(bear);
            assert!(t.kw(bear, "Deathtouch"));
            t.tokens("Treasure", 1);
        }
        "Rhino, Barreling Brute" => {
            let x = hand!("Rumbling Baloth");
            t.cast(x);
            t.attack(c);
            t.held(A, "Forest");
        }
        "Rhoda, Geist Avenger" => {
            let x = hand!("Twiddle");
            t.spell(x, Target::Object(baloth));
            t.check_pt(c, 4, 4);
        }
        "Riders of Rohan" => {
            t.cast(c);
            for x in t.tokens("Knight", 2) {
                t.check_pt(x, 2, 2);
                assert!(t.kw(x, "Trample") && t.kw(x, "Haste"));
            }
        }
        "Riders of the Mark" => {
            t.hit(c);
            t.phase(A, Step::End);
            t.held(A, n);
            t.tokens("Soldier", 4);
        }
        "Rienne, Angel of Rebirth" => {
            let kill = hand!("Murder");
            let id = field!("Kalain, Reclusive Painter");
            t.spell(kill, Target::Object(id));
            t.phase(A, Step::End);
            t.held(A, "Kalain, Reclusive Painter");
        }
        "Righteous Authority" => {
            t.spell(c, Target::Object(baloth));
            t.phase(B, Step::Main1);
            assert_eq!(t.hand(B), 4);
            t.check_pt(baloth, 8, 8);
        }
        "Rinoa, Angel Wing" => {
            let x = field!("Wind Drake");
            t.phase(A, Step::BeginCombat);
            t.check_pt(x, 3, 3);
            assert!(t.kw(x, "Vigilance"));
        }
        "Rionya, Fire Dancer" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            t.aim = Target::Object(bear);
            t.phase(A, Step::BeginCombat);
            for x in t.tokens("Bear", 2) {
                assert!(t.kw(x, "Haste"));
            }
            t.phase(A, Step::End);
            assert!(t.army(A).is_empty());
        }
        "Ripples of Undeath" => {
            t.prefer = "Shock";
            t.next();
            t.life(37, 40);
            t.held(A, "Shock");
            assert_eq!(t.g.player(A).library.len(), 21);
        }
        "Riptide Gearhulk" => {
            let spell = hand!("Shock");
            t.aim = Target::Object(baloth);
            t.cast(c);
            assert_eq!(
                t.g.obj(t.g.player(B).library[23]).card.name,
                "Rumbling Baloth"
            );
            t.prowess(t.field(A, n), spell, 2, 5);
        }
        "Rite of the Raging Storm" => {
            t.phase(B, Step::Upkeep);
            assert_eq!(t.army(B).len(), 1);
            t.check_pt(t.army(B)[0], 5, 1);
            t.phase(B, Step::End);
            assert!(t.army(B).is_empty());
        }
        "Robobrain War Mind" => {
            hand!("Island");
            hand!("Swamp");
            t.cast(c);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 2);
        }
        "Rolling Hamsphere" => {
            t.activate(c);
            t.attack(c);
            for x in t.tokens("Hamster", 3) {
                t.check_pt(x, 1, 1);
            }
            t.check_pt(c, 7, 7);
        }
        "Romulan Bird-of-Prey" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            assert_eq!(t.g.obj(c).counters.values().sum::<i32>(), 2);
        }
        "Royal Talon Fighter Jet" => {
            t.cast_x(c, 2);
            for x in t.tokens("Soldier", 2) {
                t.check_pt(x, 1, 1);
            }
        }
        "Rubblebelt Braggart" => {
            t.attack(c);
            assert!(t.kw(c, "Menace"));
        }
        "Sage-Eye Avengers" => {
            t.aim = Target::Object(drake);
            t.attack(c);
            t.held(B, "Wind Drake");
        }
        "Sally Sparrow" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(bot));
            t.tokens("Clue", 1);
        }
        "Sam, Loyal Attendant" => {
            t.phase(A, Step::BeginCombat);
            t.tokens("Food", 1);
        }
        "Sandbender Scavengers" => {
            let x = hand!("Village Rites");
            t.prefer = "Memnite";
            let a = t.legal(x, |a| matches!(a, Action::Cast { .. }));
            t.run(a);
            t.check_pt(c, 2, 2);
        }
        "Sandwurm Convergence" => {
            t.phase(A, Step::End);
            t.token("Wurm", 5, 5);
        }
        "Sanwell, Avenger Ace" => {
            t.prefer = "Memnite";
            t.attack(c);
            assert_eq!(t.count(&t.g.battlefield, "Memnite"), 3);
        }
        "Sarevok, Deathbringer" => {
            t.phase(A, Step::End);
            t.life(37, 40);
        }
        "Saruman of Many Colors" => {
            let y = hand!("Memnite");
            let z = hand!("Memnite");
            t.cast(y);
            t.cast(z);
            assert_eq!(t.g.player(B).library.len(), 23);
        }
        "Sauron, Lord of the Rings" => {
            t.prefer = "Wind Drake";
            t.cast(c);
            t.token("Army", 5, 5);
            assert_eq!(t.g.player(A).library.len(), 20);
            t.field(A, "Wind Drake");
        }
        "Savai Thundermane" => {
            let cycle = hand!("Drannith Healer");
            t.aim = Target::Object(drake);
            t.activate(cycle);
            t.held(A, "Forest");
            t.life(42, 40);
            t.dead(B, "Wind Drake");
        }
        "Scarlet Spider, Kaine" => {
            hand!("Mountain");
            t.cast(c);
            let id = t.field(A, n);
            t.dead(A, "Mountain");
            assert_eq!(t.g.obj(id).counters.values().sum::<i32>(), 1);
        }
        "Scorch Rider" => {
            let a = t.legal(c, |a| matches!(a,Action::Cast{choices,..}if choices.kicked));
            t.run(a);
            let id = t.field(A, n);
            assert!(t.kw(id, "Haste"));
        }
        "Scour the Scene" => {
            t.cast(c);
            t.token("Detective", 2, 2);
        }
        "Screeching Silcaw" => {
            field!("Bonesplitter");
            field!("Prismatic Lens");
            t.hit(c);
            assert_eq!(t.g.player(B).library.len(), 21);
        }
        "Scytheclaw" => {
            t.equip(c, bear);
            t.hit(bear);
            t.life(40, 18);
        }
        "Season of the Witch" => {
            t.hit(bear);
            t.phase(A, Step::End);
            t.dead(A, "Memnite");
            t.check_pt(bear, 2, 2);
            t.check_pt(baloth, 4, 4);
        }
        "Secure Detention" => {
            t.spell(c, Target::Object(baloth));
            t.token("Soldier", 1, 1);
        }
        "Selkie Hedge-Mage" => {
            t.hit(bear);
            t.aim = Target::Object(bear);
            t.cast(c);
            t.life(43, 38);
            t.held(A, "Runeclaw Bear");
        }
        "Selvala's Enforcer" => {
            add(&mut t, A, Zone::Library, "Shock");
            t.cast(c);
            let id = t.field(A, n);
            t.held(A, "Shock");
            t.held(B, "Forest");
            t.check_pt(id, 3, 3);
        }
        "Sengir Autocrat" => {
            t.cast(c);
            for x in t.tokens("Serf", 3) {
                t.check_pt(x, 0, 1);
            }
        }
        "Seraphic Greatsword" => {
            t.equip(c, bear);
            t.attack(bear);
            let x = t.token("Angel", 4, 4);
            assert!(t.kw(x, "Flying") && t.g.obj(x).tapped);
            t.phase(A, Step::Main2);
            t.life(40, 32);
        }
        "Seshiro the Anointed" => {
            t.hit(c);
            t.held(A, "Forest");
        }
        "Seymour Flux" => {
            t.phase(A, Step::Upkeep);
            t.life(39, 40);
            t.held(A, "Forest");
            t.check_pt(c, 6, 6);
        }
        "Shadow Urchin" => {
            t.prefer = "Runeclaw Bear";
            t.attack(c);
            t.check_pt(bear, 1, 1);
        }
        "Shadow the Hedgehog" => {
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            t.held(A, "Forest");
        }
        "Shadowborn Demon" => {
            t.aim = Target::Object(baloth);
            t.cast(c);
            t.dead(B, "Rumbling Baloth");
        }
        "Shadowfax, Lord of Horses" => {
            hand!("Hill Giant");
            t.hit(c);
            t.field(A, "Hill Giant");
            t.life(40, 33);
        }
        "Shanid, Sleepers' Scourge" => {
            let x = hand!("Isamaru, Hound of Konda");
            t.cast(x);
            t.held(A, "Forest");
            t.life(39, 40);
        }
        "Sharae of Numbing Depths" => {
            t.aim = Target::Object(baloth);
            t.cast(c);
            assert!(t.g.obj(baloth).tapped);
            assert_eq!(t.g.obj(baloth).counters.values().sum::<i32>(), 1);
            t.held(A, "Forest");
        }
        "Shark Shredder, Killer Clone" => {
            t.hit(c);
            assert_eq!(t.count(&t.g.battlefield, "Runeclaw Bear"), 2);
        }
        "Shirei, Shizo's Caretaker" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(bot));
            t.phase(A, Step::End);
            assert!(t.field(A, "Memnite") != bot);
        }
        "Shisato, Whispering Hunter" => {
            t.phase(A, Step::Upkeep);
            t.dead(A, n);
        }
        "Shoreline Looter" => {
            hand!("Mountain");
            t.prefer = "Mountain";
            t.hit(c);
            t.dead(A, "Mountain");
            t.held(A, "Forest");
        }
        "Shuri, the Black Panther" => {
            field!("Bonesplitter");
            field!("Prismatic Lens");
            t.attack(c);
            t.held(A, "Forest");
        }
        "Siege Dragon" => {
            add(&mut t, B, Zone::Battlefield, "Wall of Wood");
            t.cast(c);
            t.dead(B, "Wall of Wood");
            t.check_pt(baloth, 4, 4);
        }
        "Siege Striker" => {
            t.attack(c);
            t.check_pt(c, 3, 3);
            assert!(t.g.obj(bear).tapped && t.g.obj(bot).tapped);
        }
        "Sigarda's Aid" => {
            t.aim = Target::Object(bear);
            let x = hand!("Bonesplitter");
            t.cast(x);
            assert_eq!(t.g.obj(t.field(A, "Bonesplitter")).attached_to, Some(bear));
        }
        "Sigarda, Champion of Light" => {
            add(&mut t, A, Zone::Library, "Elite Vanguard");
            t.attack(c);
            t.held(A, "Elite Vanguard");
        }
        "Sigil of Valor" => {
            t.equip(c, bear);
            t.attack(bear);
            t.check_pt(bear, 3, 3);
        }
        "Signature Spells" => {
            for _ in 0..2 {
                add(&mut t, A, Zone::Library, "Divination");
            }
            t.cast(c);
            assert_eq!(t.count(&t.g.player(A).exile, "Divination"), 2);
        }
        "Silas Renn, Seeker Adept" => {
            let x = grave!("Bonesplitter");
            t.hit(c);
            assert!(t.granted(A, x));
        }
        "Silver Sable, Mercenary Leader" => {
            t.aim = Target::Object(bear);
            t.cast(c);
            t.check_pt(bear, 3, 3);
        }
        "Simian Sling" => {
            t.attack(c);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            t.run(Action::DeclareBlockers {
                blocks: vec![(drake, c)],
            });
            t.life(40, 39);
        }
        "Singer of Swift Rivers" => {
            let x = hand!("Shock");
            t.aim = Target::Object(bear);
            t.cast(c);
            assert_eq!(t.g.obj(bear).counters.values().sum::<i32>(), 1);
            t.spell(x, Target::Object(bear));
            t.check_pt(bear, 2, 2);
            assert_eq!(t.g.obj(bear).damage, 0);
        }
        "Six" => {
            t.attack(c);
            t.held(A, "Forest");
            t.dead(A, "Wind Drake");
            assert_eq!(t.g.player(A).library.len(), 22);
        }
        "Skittering Cicada" => {
            let x = hand!("Prismatic Lens");
            t.cast(x);
            t.check_pt(c, 4, 4);
            assert!(t.kw(c, "Trample"));
        }
        "Skullbriar, the Walking Grave" => {
            t.hit(c);
            t.check_pt(c, 2, 2);
        }
        "Skullsnatcher" => {
            t.hit(c);
            assert_eq!(t.count(&t.g.player(B).exile, "Runeclaw Bear"), 1);
        }
        "Skyclave Apparition" => {
            t.aim = Target::Object(baloth);
            t.cast(c);
            assert_eq!(t.count(&t.g.player(B).exile, "Rumbling Baloth"), 1);
        }
        "Slumbering Walker" => {
            t.cast(c);
            let id = t.field(A, n);
            t.check_pt(id, 2, 5);
            t.phase(A, Step::End);
            t.check_pt(id, 3, 6);
            t.field(A, "Walking Corpse");
        }
        "Smokestack" => {
            t.phase(A, Step::Upkeep);
            assert_eq!(t.g.obj(c).counters.values().sum::<i32>(), 1);
            t.phase(B, Step::Upkeep);
            assert_eq!(t.g.player(B).graveyard.len(), 2);
        }
        "Sokenzan Renegade" => {
            t.phase(A, Step::Upkeep);
            assert_eq!(t.g.obj(c).controller, B);
        }
        "Sokka, Swordmaster" => {
            let x = field!("Bonesplitter");
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.g.obj(x).attached_to, Some(c));
        }
        "Sokka, Tenacious Tactician" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            t.check_pt(c, 4, 4);
            t.token("Ally", 1, 1);
            t.attack(c);
            t.challenge_menace(c);
            t.phase(B, Step::Main1);
            t.check_pt(c, 3, 3);
        }
        "Solitary Sanctuary" => {
            t.aim = Target::Object(baloth);
            t.cast(c);
            assert!(t.g.obj(baloth).tapped);
            assert_eq!(t.g.obj(baloth).counters.values().sum::<i32>(), 1);
        }
        "Somnophore" => {
            t.aim = Target::Object(baloth);
            t.hit(c);
            assert!(t.g.obj(baloth).tapped);
            t.phase(B, Step::Upkeep);
            assert!(t.g.obj(baloth).tapped);
        }
        "Sonic the Hedgehog" => {
            t.attack(c);
            t.check_pt(c, 3, 5);
            t.check_pt(bear, 2, 2);
        }
        "Soul Swallower" => {
            grave!("Mountain");
            grave!("Bonesplitter");
            t.phase(A, Step::Upkeep);
            t.check_pt(c, 6, 6);
        }
        "Soul of Migration" => {
            t.cast(c);
            for x in t.tokens("Bird", 2) {
                t.check_pt(x, 1, 1);
                assert!(t.kw(x, "Flying"));
            }
        }
        "Soulblade Corrupter" => {
            let x = hand!("Travel Preparations");
            t.spell(x, Target::Object(bear));
            t.attack(bear);
            assert!(t.kw(bear, "Deathtouch"));
        }
        "Soultether Golem" => {
            let x = hand!("Runeclaw Bear");
            t.cast(x);
            assert_eq!(t.g.obj(c).counters.values().sum::<i32>(), 1);
        }
        "Sowing Mycospawn" => {
            t.prefer = "Forest";
            t.cast(c);
            assert_eq!(t.count(&t.g.battlefield, "Forest"), 7);
        }
        "Spark Rupture" => {
            t.cast(c);
            t.held(A, "Forest");
            assert_eq!(t.hand(A), 1);
        }
        "Spawn of Mayhem" => {
            t.phase(A, Step::Upkeep);
            t.life(39, 39);
        }
        "Spectacular Skywhale" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            t.check_pt(c, 4, 4);
        }
        "Spellpyre Phoenix" => {
            grave!("Censor");
            t.cast(c);
            t.held(A, "Censor");
        }
        "Spelunking" => {
            t.cast(c);
            assert_eq!(t.count(&t.g.battlefield, "Forest"), 7);
            assert_eq!(t.g.player(A).library.len(), 24);
        }
        "Sphinx of Uthuun" => {
            t.cast(c);
            assert_eq!(t.g.player(A).library.len(), 20);
            assert_eq!(t.g.player(A).graveyard.len() + t.hand(A), 7);
            assert!(t.hand(A) > 0);
        }
        "Spider-Ham, Peter Porker" => {
            t.cast(c);
            t.tokens("Food", 1);
        }
        "Spider-Man India" => {
            t.aim = Target::Object(bear);
            let x = hand!("Memnite");
            t.cast(x);
            t.check_pt(bear, 3, 3);
            assert!(t.kw(bear, "Flying"));
        }
        "Spider-Man Noir" => {
            t.attack(bear);
            t.check_pt(bear, 3, 3);
        }
        "Spider-Man, Brooklyn Visionary" => {
            t.prefer = "Forest";
            t.cast(c);
            assert_eq!(t.count(&t.g.battlefield, "Forest"), 7);
        }
        "Spider-Mobile" => {
            field!("Giant Spider");
            t.activate(c);
            t.attack(c);
            t.check_pt(c, 4, 4);
        }
        "Spirit of the Aldergard" => {
            add(&mut t, A, Zone::Library, "Snow-Covered Forest");
            t.cast(c);
            t.held(A, "Snow-Covered Forest");
        }
        "Spiteful Visions" => {
            t.phase(B, Step::Main1);
            assert_eq!(t.hand(B), 4);
            t.life(40, 38);
        }
        "Splendor Mare" => {
            t.aim = Target::Object(bear);
            t.activate(c);
            assert!(t.kw(bear, "Lifelink"));
        }
        "Sporogenic Infection" => {
            t.spell(c, Target::Object(bear));
            assert_eq!(t.g.player(B).graveyard.len(), 2);
            assert!(t.g.battlefield.contains(&bear));
        }
        "Stangg" => {
            t.cast(c);
            t.token("Warrior", 3, 4);
        }
        "Stillness in Motion" => {
            t.phase(A, Step::Upkeep);
            t.dead(A, "Forest");
            t.dead(A, "Wind Drake");
            assert_eq!(t.g.player(A).library.len(), 22);
        }
        "Sting, the Glinting Dagger" => {
            t.equip(c, bear);
            t.hit(bear);
            assert!(t.g.obj(bear).tapped);
            t.phase(B, Step::BeginCombat);
            assert!(!t.g.obj(bear).tapped);
        }
        "Stinkdrinker Bandit" => {
            t.hit(c);
            t.life(40, 36);
            t.check_pt(c, 4, 2);
        }
        "Stoic Champion" => {
            let cycle = hand!("Drannith Healer");
            t.aim = Target::Object(bear);
            t.activate(cycle);
            t.held(A, "Forest");
            t.check_pt(c, 4, 4);
        }
        "Stormbeacon Blade" => {
            let x = field!("Hill Giant");
            t.equip(c, bear);
            t.attack_group(&[bear, bot, x]);
            t.held(A, "Forest");
        }
        "Street Sweeper" => {
            let x = hand!("Wild Growth");
            let y = t.field(A, "Forest");
            t.spell(x, Target::Object(y));
            t.aim = Target::Object(y);
            t.attack(c);
            t.dead(A, "Wild Growth");
        }
        "Stunning Strike" => {
            t.spell(c, Target::Object(baloth));
            assert!(t.g.obj(baloth).tapped);
        }
        "Subway Train" => {
            t.prefer = "Forest";
            t.cast(c);
            t.held(A, "Forest");
        }
        "Sulu, Space Swashbuckler" => {
            let x = hand!("Bonesplitter");
            t.cast(x);
            t.attack(c);
            t.held(A, "Forest");
        }
        "Sumala Sentry" => {
            let x = hand!("Proteus Machine");
            t.prefer = "Bear";
            let id = t.turn_up(x);
            t.check_pt(id, 3, 3);
            assert_eq!(t.g.obj(c).counters.values().sum::<i32>(), 1);
        }
        "Sunderflock" => {
            t.cast(c);
            t.held(A, "Runeclaw Bear");
            t.held(B, "Wind Drake");
            t.held(B, "Rumbling Baloth");
            t.field(A, n);
        }
        "Surly Badgersaur" => {
            hand!("Mountain");
            let x = hand!("Fanatic of the Harrowing");
            t.cast(x);
            t.tokens("Treasure", 1);
        }
        "Sutina, Speaker of the Tajuru" => {
            t.prefer = "Forest";
            t.cast(c);
            assert_eq!(t.count(&t.g.battlefield, "Forest"), 7);
        }
        "Suurok-Class Science Vessel" => {
            t.cast(c);
            t.held(A, "Forest");
            assert_eq!(t.hand(A), 1);
        }
        "Swashbuckler Extraordinaire" => {
            t.cast(c);
            t.tokens("Treasure", 1);
        }
        "Sword of War and Peace" => {
            hand!("Mountain");
            t.equip(c, bear);
            t.hit(bear);
            t.life(41, 34);
        }
        "Sword of the Squeak" => {
            let x = hand!("Ravenous Rats");
            t.cast(x);
            assert_eq!(t.g.obj(c).attached_to, Some(t.field(A, "Ravenous Rats")));
        }
        "Sylvan Scavenging" => {
            t.aim = Target::Object(bear);
            t.phase(A, Step::End);
            t.check_pt(bear, 3, 3);
        }
        "Tackle Artist" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            t.check_pt(c, 5, 4);
        }
        "Talion's Messenger" => {
            hand!("Mountain");
            t.prefer = "Mountain";
            t.attack(c);
            t.dead(A, "Mountain");
            t.held(A, "Forest");
            t.check_pt(c, 2, 4);
        }
        "Talus Paladin" => {
            t.cast(c);
            let id = t.field(A, n);
            t.check_pt(id, 3, 4);
            assert!(t.kw(id, "Lifelink"));
        }
        "Tan Jolom, the Worldwalker" => {
            let x = t.field(A, "Island");
            t.aim = Target::Object(x);
            t.phase(A, Step::BeginCombat);
            t.check_pt(x, 3, 3);
            assert!(t.kw(x, "Vigilance"));
        }
        "Tanazir Quandrix" => {
            let x = hand!("Travel Preparations");
            t.spell(x, Target::Object(bear));
            t.aim = Target::Object(bear);
            t.cast(c);
            t.check_pt(bear, 4, 4);
        }
        "Targ Wrangler" => {
            t.prefer = "Memnite";
            t.hit(c);
            t.phase(A, Step::End);
            t.dead(A, "Memnite");
        }
        "Tatyova, Steward of Tides" => {
            let y = t.field(A, "Island");
            t.aim = Target::Object(y);
            let x = hand!("Forest");
            t.play(x);
            t.check_pt(y, 3, 3);
            assert!(t.kw(y, "Haste"));
        }
        "Tawnos, the Toymaker" => {
            let x = hand!("Rumbling Baloth");
            t.cast(x);
            t.token("Beast", 4, 4);
        }
        "Tectonic Giant" => {
            t.attack(c);
            t.life(40, 37);
        }
        "Tellah, Great Sage" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            t.token("Hero", 1, 1);
        }
        "Tendershoot Dryad" => {
            t.cast(c);
            t.phase(B, Step::Upkeep);
            t.token("Saproling", 3, 3);
        }
        "Terisian Mindbreaker" => {
            t.attack(c);
            assert_eq!(t.g.player(B).library.len(), 12);
            assert_eq!(t.g.player(B).graveyard.len(), 14);
        }
        "Territorial Dispute" => {
            t.prefer = "Forest";
            t.phase(A, Step::Upkeep);
            t.dead(A, "Forest");
            t.field(A, n);
        }
        "Territorial Gorger" => {
            let x = hand!("Eddytrail Hawk");
            t.cast(x);
            t.check_pt(c, 4, 4);
        }
        "Tether Technician" => {
            hand!("Mountain");
            t.cast(c);
            t.dead(A, "Mountain");
            t.life(40, 38);
        }
        "Tetsuko Umezawa, Pursuer" => {
            t.attack(c);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            t.run(Action::DeclareBlockers {
                blocks: vec![(enemy, c)],
            });
            t.life(40, 39);
        }
        "Teval's Judgment" => {
            let z = hand!("Raise Dead");
            t.spell(z, Target::Object(t.g.player(A).graveyard[0]));
            t.held(A, "Forest");
        }
        "Teval, Arbiter of Virtue" => {
            let x = hand!("Runeclaw Bear");
            t.cast(x);
            t.life(38, 40);
        }
        "Teysa, Opulent Oligarch" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            t.phase(A, Step::End);
            t.tokens("Clue", 1);
        }
        "The Abyss" => {
            t.aim = Target::Object(baloth);
            t.phase(B, Step::Upkeep);
            t.dead(B, "Rumbling Baloth");
        }
        "The Balrog of Moria" => {
            t.aim = Target::Object(baloth);
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            assert_eq!(t.count(&t.g.player(A).exile, n), 1);
            assert_eq!(t.count(&t.g.player(B).exile, "Rumbling Baloth"), 1);
        }
        "The Balrog, Durin's Bane" => {
            let legend = add(&mut t, B, Zone::Battlefield, "Isamaru, Hound of Konda");
            assert!(t.g.can_block(legend, c));
            assert!(!t.g.can_block(baloth, c));
            t.aim = Target::Object(baloth);
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            t.dead(B, "Rumbling Baloth");
        }
        "The Black Arrow" => {
            t.aim = Target::Object(baloth);
            t.cast(c);
            assert_eq!(t.g.obj(baloth).damage, 1);
        }
        "The Blue Spirit" => {
            let x = hand!("Memnite");
            t.phase(A, Step::BeginCombat);
            t.cast(x);
            t.held(A, "Forest");
        }
        "The Destined Warrior" => {
            t.phase(A, Step::BeginCombat);
            t.check_pt(bear, 3, 2);
            t.check_pt(bot, 2, 1);
        }
        "The Endstone" => {
            let x = hand!("Forest");
            t.play(x);
            t.held(A, "Forest");
        }
        "The Fantasticar" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            t.check_pt(c, 4, 4);
        }
        "The Fifth Doctor" => {
            t.hit(bear);
            t.phase(A, Step::End);
            t.check_pt(bear, 2, 2);
            t.check_pt(bot, 2, 2);
            t.check_pt(c, 3, 3);
        }
        "The Lost and the Damned" => {
            let x = hand!("Forceful Cultivator");
            t.cast(x);
            t.token("Spawn", 3, 3);
        }
        "The Magic Mirror" => {
            t.phase(A, Step::Upkeep);
            assert_eq!(t.g.obj(c).counters.values().sum::<i32>(), 1);
            t.held(A, "Forest");
        }
        "The Mighty Thor, Jane Foster" => {
            t.aim = Target::Object(baloth);
            t.attack(c);
            assert!(t.field(B, "Rumbling Baloth") != baloth);
        }
        "The Mycotyrant" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(bot));
            t.phase(A, Step::End);
            t.token("Fungus", 1, 1);
            t.check_pt(c, 2, 2);
        }
        "The Prima Vista" => {
            let x = hand!("Concentrate");
            t.cast(x);
            t.check_pt(c, 5, 3);
        }
        "The Red Terror" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            t.check_pt(c, 5, 4);
        }
        "The Serpent Society" => {
            let kill = hand!("Murder");
            let id = field!("Typhoid Rats");
            t.spell(kill, Target::Object(id));
            assert_eq!(t.g.player(B).graveyard.len(), 2);
        }
        "The Swarmweaver" => {
            t.cast(c);
            for x in t.tokens("Insect", 2) {
                t.check_pt(x, 1, 1);
                assert!(t.kw(x, "Flying"));
            }
        }
        "The Third Doctor" => {
            t.cast(c);
            t.tokens("Clue", 1);
            t.check_pt(t.field(A, n), 3, 3);
        }
        "The Weaver King" => {
            t.prefer = "Wind Drake";
            t.hit(c);
            assert_eq!(t.g.player(B).library.len(), 22);
            t.field(A, "Wind Drake");
        }
        "Thelonite Hermit" => {
            t.turn_up(c);
            for x in t.tokens("Saproling", 4) {
                t.check_pt(x, 2, 2);
            }
        }
        "They Came from the Pipes" => {
            t.cast(c);
            assert_eq!(
                t.g.battlefield
                    .iter()
                    .filter(|&&id| t.g.is_face_down(id))
                    .count(),
                2
            );
            assert_eq!(t.hand(A), 2);
            assert_eq!(t.g.player(A).library.len(), 19);
        }
        "Thirsting Axe" => {
            t.equip(c, bear);
            t.phase(A, Step::End);
            t.dead(A, "Runeclaw Bear");
        }
        "Thornplate Intimidator" => {
            t.cast(c);
            assert!(
                (t.g.player(B).graveyard.len() == 2 && t.g.player(B).life == 40)
                    || (t.g.player(B).life == 37 && t.g.player(B).graveyard.len() == 1)
            );
        }
        "Thought Gorger" => {
            hand!("Mountain");
            t.cast(c);
            let id = t.field(A, n);
            t.dead(A, "Mountain");
            assert_eq!(t.g.obj(id).counters.values().sum::<i32>(), 1);
        }
        "Thought Sponge" => {
            let kill = hand!("Murder");
            t.phase(B, Step::Main1);
            t.submit(Action::Pass);
            t.cast(c);
            let id = t.field(A, n);
            t.check_pt(id, 2, 2);
            t.submit(Action::Pass);
            t.spell(kill, Target::Object(id));
            t.held(A, "Forest");
        }
        "Thoughtbound Primoc" => {
            add(&mut t, B, Zone::Battlefield, "Fugitive Wizard");
            add(&mut t, B, Zone::Battlefield, "Fugitive Wizard");
            t.phase(A, Step::Upkeep);
            assert_eq!(t.g.obj(c).controller, B);
        }
        "Thran Vigil" => {
            t.aim = Target::Object(bear);
            let z = hand!("Raise Dead");
            t.spell(z, Target::Object(t.g.player(A).graveyard[0]));
            t.check_pt(bear, 3, 3);
        }
        "Throat Slitter" => {
            t.aim = Target::Object(baloth);
            t.hit(c);
            t.dead(B, "Rumbling Baloth");
        }
        "Thrumming Hivepool" => {
            t.phase(A, Step::Upkeep);
            for x in t.tokens("Sliver", 2) {
                t.check_pt(x, 1, 1);
                assert!(t.kw(x, "Haste"));
            }
        }
        "Thurid, Mare of Destiny" => {
            let x = hand!("Stormfront Pegasus");
            t.cast(x);
            assert_eq!(t.count(&t.g.battlefield, "Stormfront Pegasus"), 2);
        }
        "Tiana, Ship's Caretaker" => {
            let kill = hand!("Murder");
            let y = hand!("Pacifism");
            t.spell(y, Target::Object(baloth));
            t.spell(kill, Target::Object(baloth));
            t.phase(A, Step::End);
            t.held(A, "Pacifism");
        }
        "Tiger-Tribe Hunter" => {
            t.prefer = "Runeclaw Bear";
            t.aim = Target::Object(baloth);
            t.attack_group(&[c, bear]);
            t.dead(A, "Runeclaw Bear");
            assert_eq!(t.g.obj(baloth).damage, 2);
        }
        "Titania, Nature's Force" => {
            let x = hand!("Forest");
            t.play(x);
            t.token("Elemental", 5, 3);
        }
        "Toby, Beastie Befriender" => {
            t.cast(c);
            t.token("Beast", 4, 4);
        }
        "Tolarian Entrancer" => {
            t.attack(c);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            t.run(Action::DeclareBlockers {
                blocks: vec![(drake, c)],
            });
            t.phase(A, Step::Main2);
            assert_eq!(t.g.obj(drake).controller, A);
        }
        "Tolls of War" => {
            t.cast(c);
            t.tokens("Clue", 1);
            let x = t.army(A)[0];
            t.activate(x);
            t.token("Ally", 1, 1);
            t.held(A, "Forest");
        }
        "Total War" => {
            t.attack(bear);
            t.dead(A, "Memnite");
            t.check_pt(bear, 2, 2);
        }
        "Tragedy Feaster" => {
            t.prefer = "Forest";
            t.phase(A, Step::End);
            t.dead(A, "Forest");
        }
        "Traxos, Scourge Eternal" => {
            let x = hand!("Memnite");
            t.hit(c);
            t.cast(x);
            assert!(!t.g.obj(c).tapped);
        }
        "Trepanation Blade" => {
            t.equip(c, bear);
            t.attack(bear);
            t.dead(B, "Forest");
            t.check_pt(bear, 3, 2);
        }
        "Tri-Sentinel, Act of Vengeance" => {
            t.aim = Target::Object(baloth);
            t.cast(c);
            assert_eq!(t.g.obj(baloth).damage, 3);
        }
        "Triceraton Commander" => {
            let x = field!("Colossal Dreadmaw");
            t.attack(c);
            t.check_pt(x, 7, 7);
            assert!(t.kw(x, "Flying"));
        }
        "Triumph of Cruelty" => {
            field!("Colossal Dreadmaw");
            t.phase(A, Step::Upkeep);
            assert_eq!(t.hand(B), 2);
            assert_eq!(t.g.player(B).graveyard.len(), 2);
        }
        "Trusted Advisor" => {
            t.phase(A, Step::Upkeep);
            t.held(A, n);
        }
        "Twilight Prophet" => {
            t.cast(c);
            t.phase(A, Step::Upkeep);
            t.held(A, "Forest");
        }
        "Twisted Embrace" => {
            t.aim = Target::Object(baloth);
            t.spell(c, Target::Object(bear));
            t.dead(B, "Rumbling Baloth");
            t.check_pt(bear, 3, 3);
        }
        "Tymna the Weaver" => {
            t.hit(bear);
            t.life(39, 38);
            t.held(A, "Forest");
        }
        "Tyranid Harridan" => {
            t.hit(c);
            let x = t.token("Tyranid", 1, 1);
            assert!(t.kw(x, "Flying"));
        }
        "U.S.Agent, John Walker" => {
            t.cast(c);
            let id = t.field(A, n);
            let x = t.field(A, "Sturdy Shield");
            assert_eq!(t.g.obj(x).attached_to, Some(id));
        }
        "U.S.S. Enterprise-C, Time-Tossed" => {
            hand!("Mountain");
            t.cast(c);
            t.dead(A, "Mountain");
            t.held(A, "Forest");
        }
        "U.S.S. Voyager, Lone Wanderer" => {
            t.cast(c);
            assert_eq!(t.count(&t.g.battlefield, "Forest"), 7);
            assert_eq!(t.count(&t.g.battlefield, "Plains"), 7);
        }
        "Uhura, Xenolinguist" => {
            let x = hand!("Runeclaw Bear");
            t.cast(x);
            t.held(A, "Forest");
        }
        "Ultimate Green Goblin" => {
            hand!("Mountain");
            t.phase(A, Step::Upkeep);
            t.dead(A, "Mountain");
            t.tokens("Treasure", 1);
        }
        "Ulvenwald Bear" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(enemy));
            t.aim = Target::Object(bear);
            t.cast(c);
            t.check_pt(bear, 4, 4);
        }
        "Undergrowth Champion" => {
            let x = hand!("Forest");
            t.play(x);
            t.check_pt(c, 3, 3);
        }
        "Underworld Breach" => {
            t.phase(A, Step::End);
            t.dead(A, n);
        }
        "Unlucky Cabbage Merchant" => {
            t.cast(c);
            t.tokens("Food", 1);
        }
        "Unlucky Witness" => {
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            assert_eq!(t.count(&t.g.player(A).exile, "Forest"), 1);
            assert_eq!(t.count(&t.g.player(A).exile, "Wind Drake"), 1);
        }
        "Unnatural Hunger" => {
            t.spell(c, Target::Object(baloth));
            t.phase(B, Step::Upkeep);
            assert!(t.g.player(B).life == 36 || t.g.player(B).graveyard.len() == 2);
        }
        "Unsettled Mariner" => {
            let x = add(&mut t, B, Zone::Hand, "Twiddle");
            t.phase(B, Step::Main1);
            t.spell(x, Target::Object(bear));
            assert!(!t.g.obj(bear).tapped);
        }
        "Unstoppable Slasher" => {
            t.hit(c);
            t.life(40, 19);
        }
        "Urban Utopia" => {
            t.spell(c, Target::Object(t.field(A, "Island")));
            t.held(A, "Forest");
        }
        "Ureni of the Unwritten" => {
            add(&mut t, A, Zone::Library, "Shivan Dragon");
            t.cast(c);
            t.field(A, "Shivan Dragon");
        }
        "Valkyrie's Call" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(bot));
            let x = t.field(A, "Memnite");
            t.check_pt(x, 2, 2);
            assert!(t.kw(x, "Flying"));
        }
        "Vashta Nerada" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(enemy));
            t.phase(A, Step::End);
            t.check_pt(c, 2, 2);
        }
        "Vastwood Hydra" => {
            let kill = hand!("Murder");
            t.cast_x(c, 3);
            let id = t.field(A, n);
            t.aim = Target::Object(bear);
            t.spell(kill, Target::Object(id));
            t.check_pt(bear, 5, 5);
        }
        "Vaultborn Tyrant" => {
            t.cast(c);
            t.life(43, 40);
            t.held(A, "Forest");
        }
        "Vedalken Aethermage" => {
            let x = field!("Muscle Sliver");
            t.aim = Target::Object(x);
            t.cast(c);
            t.held(A, "Muscle Sliver");
        }
        "Veiled Apparition" => {
            let x = add(&mut t, B, Zone::Hand, "Memnite");
            t.phase(B, Step::Main1);
            t.cast(x);
            t.check_pt(c, 3, 3);
        }
        "Veiled Sentry" => {
            let x = add(&mut t, B, Zone::Hand, "Twiddle");
            t.phase(B, Step::Main1);
            t.spell(x, Target::Object(baloth));
            t.check_pt(c, 1, 1);
        }
        "Vengeful Creeper" => {
            t.aim = Target::Object(enemy);
            t.turn_up(c);
            t.dead(B, "Memnite");
        }
        "Venom, Eddie Brock" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(bot));
            t.check_pt(c, 7, 5);
        }
        "Vesperlark" => {
            grave!("Llanowar Elves");
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            t.field(A, "Llanowar Elves");
        }
        "Veteran Ice Climber" => {
            t.attack(c);
            t.dead(B, "Forest");
            assert_eq!(t.g.player(B).library.len(), 24);
        }
        "Vibranium Strike Gauntlets" => {
            t.aim = Target::Object(bear);
            t.cast(c);
            let id = t.field(A, n);
            assert_eq!(t.g.obj(id).attached_to, Some(bear));
            t.check_pt(bear, 5, 2);
            assert!(t.kw(bear, "Trample"));
        }
        "Vine Gecko" => {
            let x = hand!("Murasa Sproutling");
            let a = t.legal(x, |a| matches!(a,Action::Cast{choices,..}if choices.kicked));
            t.run(a);
            t.check_pt(c, 3, 3);
        }
        "Visions of Brutality" => {
            t.spell(c, Target::Object(bear));
            t.hit(bear);
            t.life(38, 38);
        }
        "Vodalian Tide Mage" => {
            t.hit(bear);
            t.held(A, "Runeclaw Bear");
        }
        "Void Beckoner" => {
            t.aim = Target::Object(bear);
            t.activate(c);
            assert!(t.kw(bear, "Deathtouch"));
        }
        "Voldaren Ambusher" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(B));
            t.aim = Target::Object(baloth);
            t.cast(c);
            assert_eq!(t.g.obj(baloth).damage, 1);
        }
        "Volition Reins" => {
            t.hit(bear);
            t.spell(c, Target::Object(bear));
            assert!(!t.g.obj(bear).tapped);
        }
        "Voracious Hydra" => {
            t.cast_x(c, 2);
            let id = t.field(A, n);
            t.check_pt(id, 4, 5);
            assert_eq!(t.g.obj(id).counters.values().sum::<i32>(), 4);
        }
        "Voracious Tome-Skimmer" => {
            let x = hand!("Shock");
            t.phase(B, Step::Upkeep);
            t.submit(Action::Pass);
            t.spell(x, Target::Player(B));
            t.life(39, 38);
            t.held(A, "Forest");
        }
        "Vorosh, the Hunter" => {
            t.hit(c);
            t.check_pt(c, 12, 12);
        }
        "Vraska Joins Up" => {
            t.cast(c);
            assert!(
                t.kw(bear, "Deathtouch") && t.kw(bot, "Deathtouch") && !t.kw(baloth, "Deathtouch")
            );
        }
        "Vrock" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(bot));
            t.phase(A, Step::End);
            t.life(40, 37);
        }
        "Vulture, Feathered Fiend" => {
            t.hit(c);
            t.check_pt(c, 3, 5);
            t.held(A, "Forest");
        }
        "Vulture, Scheming Scavenger" => {
            let x = field!("Doctor Doom");
            t.attack(c);
            assert!(t.kw(x, "Flying"));
        }
        "Wakening Sun's Avatar" => {
            t.cast(c);
            t.dead(A, "Runeclaw Bear");
            t.dead(B, "Rumbling Baloth");
            t.dead(B, "Wind Drake");
            t.field(A, n);
        }
        "Wakka, Devoted Guardian" => {
            t.hit(c);
            t.dead(B, "Memnite");
            t.check_pt(c, 5, 5);
        }
        "Walltop Sentries" => {
            grave!("Environmental Sciences");
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            t.life(42, 40);
        }
        "Wan Shi Tong, All-Knowing" => {
            t.aim = Target::Object(baloth);
            t.cast(c);
            assert_eq!(t.count(&t.g.player(B).library, "Rumbling Baloth"), 1);
            assert!([1, 24]
                .iter()
                .any(|&x| t.g.obj(t.g.player(B).library[x]).card.name == "Rumbling Baloth"));
            for id in t.tokens("Spirit", 2) {
                t.check_pt(id, 1, 1);
                assert!(!t.g.can_block(baloth, id));
            }
        }
        "War Elemental" => {
            t.cast(c);
            t.dead(A, n);
        }
        "Warrior's Resolve" => {
            t.attack_group(&[bear, bot]);
            t.phase(A, Step::End);
            t.check_pt(bot, 2, 2);
            t.held(A, "Forest");
        }
        "Wasteland Strangler" => {
            add(&mut t, B, Zone::Exile, "Plains");
            t.aim = Target::Object(baloth);
            t.cast(c);
            t.dead(B, "Plains");
            t.check_pt(baloth, 1, 1);
        }
        "Watcher for Tomorrow" => {
            let kill = hand!("Murder");
            t.cast(c);
            let id = t.field(A, n);
            assert_eq!(t.g.player(A).exile.len(), 1);
            t.spell(kill, Target::Object(id));
            assert_eq!(t.hand(A), 1);
            assert!(t.g.player(A).exile.is_empty());
        }
        "Watchful Blisterzoa" => {
            let kill = hand!("Murder");
            t.cast(c);
            let id = t.field(A, n);
            t.spell(kill, Target::Object(id));
            t.held(A, "Forest");
        }
        "Watchful Radstag" => {
            let x = hand!("Hill Giant");
            t.cast(x);
            assert_eq!(t.army(A).len(), 1);
            t.check_pt(c, 3, 3);
        }
        "Wave of Rats" => {
            let kill = hand!("Murder");
            t.hit(c);
            t.spell(kill, Target::Object(c));
            assert!(t.field(A, n) != c);
        }
        "Wavesifter" => {
            t.cast(c);
            t.tokens("Clue", 2);
        }
        "Wedgelight Rammer" => {
            t.cast(c);
            t.token("Robot", 2, 2);
        }
        "West Wind Avatar" => {
            t.prefer = "Forest";
            t.cast(c);
            t.dead(A, "Forest");
            t.life(43, 40);
        }
        "Wheel of Torture" => {
            t.phase(B, Step::Upkeep);
            t.life(40, 39);
        }
        "Wicked Guardian" => {
            t.aim = Target::Object(bear);
            t.cast(c);
            t.dead(A, "Runeclaw Bear");
            t.held(A, "Forest");
        }
        "Wild Mammoth" => {
            add(&mut t, B, Zone::Battlefield, "Elite Vanguard");
            t.phase(A, Step::Upkeep);
            assert_eq!(t.g.obj(c).controller, B);
        }
        "Wildwood Mentor" => {
            let x = hand!("Kalain, Reclusive Painter");
            t.cast(x);
            t.check_pt(c, 2, 2);
        }
        "Wildwood Tracker" => {
            t.attack(c);
            t.check_pt(c, 2, 2);
        }
        "Wilfred Mott" => {
            add(&mut t, A, Zone::Library, "Wind Drake");
            t.phase(A, Step::Upkeep);
            assert_eq!(t.g.obj(c).counters.values().sum::<i32>(), 1);
            t.field(A, "Wind Drake");
        }
        "Wind Zendikon" => {
            let kill = hand!("Murder");
            let id = t.field(A, "Island");
            t.spell(c, Target::Object(id));
            t.spell(kill, Target::Object(id));
            t.held(A, "Island");
        }
        "Wingmate Roc" => {
            t.hit(bear);
            t.cast(c);
            let x = t.token("Bird", 3, 4);
            assert!(t.kw(x, "Flying"));
        }
        "Wingnut, Bat on the Belfry" => {
            let x = hand!("Runeclaw Bear");
            t.cast(x);
            assert!(t.kw(c, "Flying"));
        }
        "Winota, Joiner of Forces" => {
            add(&mut t, A, Zone::Library, "Elite Vanguard");
            t.attack(bear);
            let x = t.field(A, "Elite Vanguard");
            assert!(t.g.obj(x).tapped);
        }
        "Winter, Misanthropic Guide" => {
            t.phase(A, Step::Upkeep);
            t.held(A, "Forest");
            t.held(A, "Wind Drake");
            assert_eq!(t.hand(B), 5);
        }
        "Witch-king, Bringer of Ruin" => {
            t.attack(c);
            t.dead(B, "Memnite");
            t.check_pt(drake, 2, 2);
        }
        "Witch-king, Sky Scourge" => {
            t.attack(c);
            assert_eq!(t.g.player(A).exile.len(), 5);
        }
        "Wondrous Crucible" => {
            t.phase(A, Step::End);
            assert_eq!(t.g.player(A).library.len(), 23);
            assert_eq!(t.g.player(A).exile.len(), 1);
            assert_eq!(t.g.player(A).graveyard.len(), 3);
        }
        "Woodlurker Mimic" => {
            let x = hand!("Creakwood Liege");
            t.cast(x);
            t.check_pt(c, 6, 7);
            assert!(t.kw(c, "Wither"));
        }
        "World Queller" => {
            t.phase(A, Step::End);
            t.phase(A, Step::Upkeep);
            assert_eq!(t.g.player(A).graveyard.len(), 3);
            assert_eq!(t.g.player(B).graveyard.len(), 2);
        }
        "Worldslayer" => {
            t.equip(c, bear);
            t.hit(bear);
            assert_eq!(t.g.battlefield.len(), 1);
            t.field(A, n);
        }
        "Wrangler of the Damned" => {
            t.phase(A, Step::End);
            t.token("Spirit", 2, 2);
        }
        "Wrath of Marit Lage" => {
            let x = field!("Goblin Piker");
            t.cast(c);
            assert!(t.g.obj(x).tapped && !t.g.obj(bear).tapped);
        }
        "Wretched Camel" => {
            grave!("Desert");
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            assert_eq!(t.hand(B), 1);
        }
        "Xyris, the Writhing Storm" => {
            let x = hand!("Ancestral Recall");
            t.spell(x, Target::Player(B));
            t.tokens("Snake", 3);
        }
        "Y'shtola, Night's Blessed" => {
            let x = field!("Rumbling Baloth");
            t.hit(x);
            t.phase(A, Step::End);
            t.held(A, "Forest");
        }
        "Yorvo, Lord of Garenbrig" => {
            let x = hand!("Colossal Dreadmaw");
            t.cast(c);
            let id = t.field(A, n);
            t.cast(x);
            t.check_pt(id, 6, 6);
        }
        "Yuma, Proud Protector" => {
            t.prefer = "Forest";
            t.cast(c);
            t.dead(A, "Forest");
            t.held(A, "Forest");
        }
        "Yuna, Hope of Spira" => {
            grave!("Glorious Anthem");
            t.phase(A, Step::End);
            let x = t.field(A, "Glorious Anthem");
            assert_eq!(t.g.obj(x).counters.values().sum::<i32>(), 1);
        }
        "Yuriko, the Tiger's Shadow" => {
            add(&mut t, A, Zone::Library, "Wind Drake");
            t.hit(c);
            t.held(A, "Wind Drake");
            t.life(40, 36);
        }
        "Zada, Hedron Grinder" => {
            let x = hand!("Giant Growth");
            t.spell(x, Target::Object(c));
            t.check_pt(bear, 5, 5);
            t.check_pt(bot, 4, 4);
            t.check_pt(baloth, 4, 4);
        }
        "Zoraline, Cosmos Caller" => {
            t.attack(c);
            t.life(39, 40);
            t.field(A, "Walking Corpse");
        }
        "Acid-Spewer Dragon" | "Belltoll Dragon" | "Herdchaser Dragon" | "Shieldhide Dragon"
        | "Stormwing Dragon" => {
            let dragon = field!("Shivan Dragon");
            let id = t.turn_up(c);
            t.check_pt(id, 4, 4);
            t.check_pt(dragon, 6, 6);
            t.check_pt(bear, 2, 2);
        }
        "Billowing Shriekmass" | "Dark Matter Manipulator" => {
            t.cast(c);
            assert_eq!(t.g.player(A).graveyard.len(), 5);
            t.dead(A, "Forest");
            t.dead(A, "Wind Drake");
        }
        "Borg Scout Sphere" | "Fblthp, the Lost" => {
            t.cast(c);
            t.held(A, "Forest");
            assert_eq!(t.hand(A), 1);
        }
        "Ixalan's Binding" | "Malfunctioning Holodeck" | "Memory Trap" => {
            t.aim = Target::Object(baloth);
            t.cast(c);
            assert_eq!(t.count(&t.g.player(B).exile, "Rumbling Baloth"), 1);
        }
        "Eddytrail Hawk" | "Maulfist Doorbuster" | "Voltaic Brawler" => {
            t.cast(c);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 2);
        }
        "Ordeal of Erebos"
        | "Ordeal of Heliod"
        | "Ordeal of Nylea"
        | "Ordeal of Purphoros"
        | "Ordeal of Thassa" => {
            t.spell(c, Target::Object(bear));
            let aura = t.field(A, n);
            t.attack(bear);
            t.check_pt(bear, 3, 3);
            assert!(t.g.battlefield.contains(&aura));
            // Separate the third counter from combat damage and the normal draw.
            t.next();
            t.attack(bear);
            t.check_pt(bear, 4, 4);
            assert!(t.g.battlefield.contains(&aura));
            t.next();
            let before = t.g.clone();
            t.aim = Target::Player(B);
            t.attack(bear);
            t.check_pt(bear, 5, 5);
            t.dead(A, n);
            assert!(!t.g.battlefield.contains(&aura));
            match n {
                "Ordeal of Heliod" => assert_eq!(t.g.player(A).life, before.player(A).life + 10),
                "Ordeal of Purphoros" => assert_eq!(t.g.player(B).life, before.player(B).life - 3),
                "Ordeal of Thassa" => assert_eq!(t.hand(A), before.player(A).hand.len() + 2),
                "Ordeal of Erebos" => assert_eq!(t.hand(B) + 2, before.player(B).hand.len()),
                "Ordeal of Nylea" => {
                    let lands: Vec<_> = t.g.battlefield.iter()
                        .filter(|id| !before.battlefield.contains(id)).collect();
                    assert_eq!(lands.len(), 2);
                    assert!(lands.iter().all(|&&id| t.g.obj(id).controller == A
                        && t.g.obj(id).tapped
                        && matches!(t.g.obj(id).card.name.as_str(), "Forest" | "Plains")));
                }
                _ => unreachable!()
            }
        }
        "Drainpipe Vermin" | "Insidious Bookworms" => {
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            assert_eq!(t.hand(B), 1);
            assert_eq!(t.g.player(B).graveyard.len(), 2);
        }
        "Guile" | "Vigor" => {
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            assert_eq!(t.count(&t.g.player(A).library, n), 1);
        }
        "Miara, Thorn of the Glade" | "Midnight Entourage" => {
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            t.life(39, 40);
            t.held(A, "Forest");
        }
        "\"Ach! Hans, Run!\"" => {
            t.until(|g| matches!(g.pending(), Decision::NameCard { .. }));
            t.run(Action::NameCard {
                name: "Wind Drake".into(),
            });
            let x = t.field(A, "Wind Drake");
            assert!(t.kw(x, "Haste"));
            t.phase(A, Step::End);
            assert_eq!(t.count(&t.g.player(A).exile, "Wind Drake"), 1);
        }
        "Acclaimed Contender" => {
            field!("White Knight");
            add(&mut t, A, Zone::Library, "Bonesplitter");
            t.prefer = "Bonesplitter";
            t.cast(c);
            t.held(A, "Bonesplitter");
            assert_eq!(t.g.player(A).library.len(), 25);
        }
        "Adrestia" => {
            let x = field!("Royal Assassin");
            let mut a = t.legal(c, |a| matches!(a, Action::Activate { .. }));
            if let Action::Activate { choices, .. } = &mut a {
                choices.tap = vec![x];
            }
            t.run(a);
            assert!(t.g.obj(x).tapped);
            assert!(!t.g.can_block(baloth, c));
            t.attack(c);
            t.held(A, "Forest");
            assert!(t.g.characteristics(c).types.has_subtype("Assassin"));
            t.phase(B, Step::Main1);
            assert!(!t.g.characteristics(c).types.has_subtype("Assassin"));
        }
        "Alex Wilder, Runaway" => {
            grave!("Island");
            let a = t.legal(c, |a| matches!(a, Action::Cast { .. }));
            t.run(a);
            let x = t.field(A, n);
            t.check_pt(x, 3, 3);
            t.hit(x);
            t.life(40, 37);
            t.phase(B, Step::Main1);
            t.check_pt(x, 1, 3);
        }
        "Amalia Benavides Aguirre" => {
            let x = hand!("Revitalize");
            t.cast(x);
            t.held(A, "Forest");
            t.check_pt(c, 3, 3);
            t.life(43, 40);
        }
        "Aminatou, Veil Piercer" => {
            t.phase(A, Step::Upkeep);
            t.sight(true, 2);
        }
        "Ancient Bronze Dragon" => {
            t.aim = Target::Object(bear);
            t.max_targets = true;
            t.hit(c);
            let roll = t
                .events
                .iter()
                .find_map(|e| {
                    if let Event::DiceRolled {
                        player: A,
                        sides: 20,
                        result,
                    } = e
                    {
                        Some(*result)
                    } else {
                        None
                    }
                })
                .unwrap();
            assert!((1..=20).contains(&roll));
            t.check_pt(bear, 2 + roll, 2 + roll);
        }
        "Angel of Unity" => {
            let x = hand!("Soul Warden");
            let y = hand!("Soul Warden");
            t.cast(c);
            t.cast(y);
            t.cast(x);
            let mut power = 0;
            for &i in &t.g.battlefield {
                if t.g.obj(i).card.name == "Soul Warden" {
                    power += t.g.card_view(i).power.unwrap();
                }
            }
            assert_eq!(power, 4);
        }
        "Arden Angel" => {
            for _ in 0..10 {
                t.phase(A, Step::Upkeep);
                if t.count(&t.g.battlefield, n) == 1 {
                    break;
                }
                t.phase(A, Step::Main1);
            }
            t.field(A, n);
            assert!(t.events.iter().any(|e| matches!(
                e,
                Event::DiceRolled {
                    player: A,
                    sides: 4,
                    result: 1
                }
            )));
        }
        "Ashiok's Erasure" => {
            let x = add(&mut t, B, Zone::Hand, "Memnite");
            let other = add(&mut t, B, Zone::Hand, "Memnite");
            let kill = hand!("Disenchant");
            t.phase(B, Step::Main1);
            t.submit(Action::cast(x, vec![]));
            if t.g.pending().player() == Some(B) {
                t.submit(Action::Pass);
            }
            t.cast(c);
            assert_eq!(t.count(&t.g.player(B).exile, "Memnite"), 1);
            assert!(!t.granted(B, other));
            if t.g.pending().player() == Some(B) {
                t.submit(Action::Pass);
            }
            let id = t.field(A, n);
            t.spell(kill, Target::Object(id));
            assert_eq!(t.count(&t.g.player(B).hand, "Memnite"), 2);
            assert!(t.granted(B, other));
        }
        "Biowaste Blob" => {
            let commander =
                t.g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
            t.cast(commander);
            let x = t.field(A, "Isamaru, Hound of Konda");
            assert!(t.g.is_commander(x));
            t.phase(A, Step::Upkeep);
            t.check_pt(c, 2, 2);
            t.token("Ooze", 2, 2);
        }
        "Bismuth Mindrender" => {
            t.attack(c);
            t.challenge_menace(c);
            t.phase(A, Step::Main2);
            assert_eq!(t.count(&t.g.player(B).exile, "Forest"), 1);
            t.field(A, "Wind Drake");
            t.life(37, 36);
        }
        "Bloodstoke Howler" => {
            let x = field!("Rumbling Baloth");
            let id = t.turn_up(c);
            t.check_pt(id, 6, 4);
            t.check_pt(x, 7, 4);
            t.check_pt(baloth, 4, 4);
            t.phase(B, Step::Main1);
            t.check_pt(x, 4, 4);
        }
        "Bronze Bombshell" => {
            let x = add(&mut t, B, Zone::Hand, "Control Magic");
            for _ in 0..4 {
                add(&mut t, B, Zone::Battlefield, "Island");
            }
            t.phase(B, Step::Main1);
            t.spell(x, Target::Object(c));
            t.dead(A, n);
            t.life(40, 33);
        }
        "Cabal Therapist" => {
            add(&mut t, B, Zone::Hand, "Memnite");
            add(&mut t, B, Zone::Hand, "Memnite");
            t.prefer = "Runeclaw Bear";
            t.until(|g| matches!(g.pending(), Decision::NameCard { .. }));
            t.run(Action::NameCard {
                name: "Memnite".into(),
            });
            assert_eq!(t.count(&t.g.player(B).graveyard, "Memnite"), 2);
            t.dead(A, "Runeclaw Bear");
            t.attack(c);
            t.challenge_menace(c);
        }
        "Caged Sun" => {
            let remove = hand!("Disenchant");
            let red = add(&mut t, B, Zone::Battlefield, "Raging Goblin");
            let x = field!("Raging Goblin");
            t.cast(c);
            t.check_pt(x, 2, 2);
            t.check_pt(bear, 2, 2);
            let land =
                *t.g.battlefield
                    .iter()
                    .find(|&&id| !t.g.obj(id).tapped && t.g.obj(id).card.name == "Mountain")
                    .unwrap();
            t.run(Action::ActivateMana {
                source: land,
                index: 0,
                color: None,
            });
            assert_eq!(t.g.player(A).pool.count(Color::R.index()), 2);
            t.check_pt(red, 1, 1);
            t.check_pt(bear, 2, 2);
            t.spell(remove, Target::Object(t.field(A, n)));
            t.check_pt(x, 1, 1);
            t.check_pt(red, 1, 1);
        }
        "Carth the Lion" => {
            add(&mut t, A, Zone::Library, "Vraska, Swarm's Eminence");
            t.cast(c);
            t.held(A, "Vraska, Swarm's Eminence");
        }
        "Cephalid Inkmage" => {
            t.cast(c);
            t.sight(true, 3);
        }
        "Chaotic Goo" => {
            t.cast(c);
            let id = t.field(A, n);
            t.check_pt(id, 3, 3);
            t.phase(A, Step::Upkeep);
            let won = t
                .events
                .iter()
                .find_map(|e| {
                    if let Event::CoinFlipped { won, player: A, .. } = e {
                        Some(*won)
                    } else {
                        None
                    }
                })
                .unwrap();
            let d = if won { 4 } else { 2 };
            t.check_pt(id, d, d);
        }
        "Chicken Egg" => {
            for _ in 0..20 {
                t.phase(A, Step::Upkeep);
                if !t.g.battlefield.contains(&c) {
                    break;
                }
                t.phase(A, Step::Main1);
            }
            t.dead(A, n);
            t.token("Bird", 4, 4);
            assert!(t.events.iter().any(|e| matches!(
                e,
                Event::DiceRolled {
                    player: A,
                    sides: 6,
                    result: 6
                }
            )));
        }
        "Chomping Mastasaur" => {
            hand!("Runeclaw Bear");
            t.cast(c);
            t.life(40, 38);
            t.dead(A, "Runeclaw Bear");
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.g.player(A).library.len(), 24);
            let id = t.field(A, n);
            t.next();
            t.prefer = "Wind Drake";
            t.attack(id);
            t.life(40, 35);
            t.dead(A, "Wind Drake");
            assert_eq!(t.hand(A), 2);
            assert_eq!(t.g.player(A).library.len(), 22);
        }
        "Cosmic Horror" => {
            t.phase(A, Step::Upkeep);
            t.dead(A, n);
            t.life(33, 40);
        }
        "Crystal Golem" => {
            t.phase(A, Step::End);
            assert!(t.g.is_phased_out(c));
            t.phase(A, Step::Upkeep);
            assert!(!t.g.is_phased_out(c));
        }
        "Deathforge Shaman" => {
            let mut a = Action::cast(c, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.times = 2;
            }
            t.run(a);
            t.life(40, 36);
        }
        "Draco" => {
            t.phase(A, Step::Upkeep);
            t.dead(A, n);
        }
        "Dragon's Rage Channeler" => {
            grave!("Bonesplitter");
            t.check_pt(c, 1, 1);
            assert!(!t.kw(c, "Flying"));
            let x = hand!("Faithless Looting");
            t.cast(x);
            t.sight(true, 1);
            t.check_pt(c, 3, 3);
            assert!(t.kw(c, "Flying"));
            assert!(t.g.must_attack(c));
        }
        "Dwarven Soldier" => {
            let x = add(&mut t, B, Zone::Battlefield, "Bellowing Saddlebrute");
            let mut defend = t.clone();
            defend.oppose(&[x]);
            defend.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            defend.run(Action::DeclareBlockers {
                blocks: vec![(c, x)],
            });
            defend.check_pt(c, 2, 3);
            t.attack(c);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            t.run(Action::DeclareBlockers {
                blocks: vec![(x, c)],
            });
            t.check_pt(c, 2, 3);
        }
        "Dáin Ironfoot" => {
            t.aim = Target::Object(bear);
            t.cast(c);
            let axe = t.field(A, "Axe");
            assert_eq!(t.g.obj(axe).attached_to, Some(bear));
            t.check_pt(bear, 3, 2);
            let x = t.field(A, n);
            t.next();
            t.attack_group(&[x, bear]);
            assert!(t.kw(bear, "DoubleStrike"));
            t.phase(A, Step::Main2);
            t.life(40, 33);
        }
        "Dáin's Company" => {
            let dwarf = field!("Dwarven Trader");
            let kill = hand!("Murder");
            add(&mut t, A, Zone::Library, "Bonesplitter");
            t.prefer = "Bonesplitter";
            t.cast(c);
            t.held(A, "Bonesplitter");
            assert_eq!(t.g.player(A).library.len(), 25);
            let x = t.field(A, n);
            assert!(t.kw(x, "Lifelink"));
            t.spell(kill, Target::Object(dwarf));
            assert!(!t.kw(x, "Lifelink"));
        }
        "Earthshaker Khenra" => {
            t.aim = Target::Object(enemy);
            t.cast(c);
            let id = t.field(A, n);
            assert!(!t.g.can_block(enemy, id));
            assert!(t.g.can_block(baloth, id));
            t.hit(id);
            t.life(40, 38);
        }
        "Earwig Squad" => {
            let x = field!("Raging Goblin");
            t.hit(x);
            let a = t.legal(
                c,
                |a| matches!(a,Action::Cast{choices,..}if choices.alt.is_some()),
            );
            t.run(a);
            assert_eq!(t.g.player(B).exile.len(), 3);
            assert_eq!(t.g.player(B).library.len(), 22);
        }
        "East-Mark Cavalier" => {
            let x = add(&mut t, B, Zone::Battlefield, "Bellowing Saddlebrute");
            t.attack(c);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            t.run(Action::DeclareBlockers {
                blocks: vec![(x, c)],
            });
            t.phase(A, Step::Main2);
            t.dead(B, "Bellowing Saddlebrute");
        }
        "Elrond, Lord of Rivendell" => {
            let x = hand!("Memnite");
            t.cast(c);
            t.sight(false, 1);
            assert!(!t
                .events
                .iter()
                .any(|e| matches!(e, Event::RingTempted { .. })));
            t.cast(x);
            assert_eq!(
                t.events
                    .iter()
                    .filter(|e| matches!(
                        e,
                        Event::RingTempted {
                            player: A,
                            bearer: Some(_)
                        }
                    ))
                    .count(),
                1
            );
        }
        "Erhnam Djinn" => {
            t.aim = Target::Object(baloth);
            assert!(t.g.can_block(bear, baloth));
            t.phase(A, Step::Upkeep);
            assert!(!t.g.can_block(bear, baloth));
            assert!(t.g.can_block(bear, enemy));
        }
        "Erica Ortegas, Plucky Pilot" => {
            hand!("Island");
            t.attack(c);
            assert_eq!(t.count(&t.g.battlefield, "Island"), 8);
            t.prefer = "Island";
            t.phase(A, Step::End);
            assert_eq!(t.hand(A), 1);
            t.held(A, "Island");
            assert_eq!(t.count(&t.g.battlefield, "Island"), 7);
        }
        "Fatal Mutation" => {
            let x = hand!("Ainok Survivalist");
            let a = t.legal(
                x,
                |a| matches!(a,Action::Cast{choices,..}if choices.face_down),
            );
            t.run(a);
            let id = *t.g.battlefield.last().unwrap();
            assert!(t.g.is_face_down(id));
            t.spell(c, Target::Object(id));
            t.activate(id);
            t.dead(A, "Ainok Survivalist");
            t.dead(A, n);
        }
        "Fear of Impostors" => {
            let x = add(&mut t, B, Zone::Hand, "Memnite");
            t.phase(B, Step::Main1);
            t.submit(Action::cast(x, vec![]));
            if t.g.pending().player() == Some(B) {
                t.submit(Action::Pass);
            }
            t.cast(c);
            t.dead(B, "Memnite");
            assert_eq!(t.g.player(B).library.len(), 22);
            assert_eq!(
                t.g.battlefield
                    .iter()
                    .filter(|&&x| t.g.obj(x).controller == B && t.g.is_face_down(x))
                    .count(),
                1
            );
        }
        "Fickle Efreet" => {
            t.hit(c);
            let won = t
                .events
                .iter()
                .find_map(|e| {
                    if let Event::CoinFlipped { player: A, won, .. } = e {
                        Some(*won)
                    } else {
                        None
                    }
                })
                .unwrap();
            assert_eq!(t.g.obj(c).controller, if won { A } else { B });
        }
        "Forbidding Spirit" => {
            t.cast(c);
            t.phase(B, Step::Main1);
            assert!(!t.g.attack_is_free(baloth, Target::Player(A)));
            t.phase(A, Step::Main1);
            assert!(t.g.attack_is_free(baloth, Target::Player(A)));
        }
        "Fortune, Loyal Steed" => {
            t.cast(c);
            t.sight(false, 2);
            let x = t.field(A, n);
            t.next();
            let a = t.legal(
                x,
                |a| matches!(a,Action::Activate{choices,..} if !choices.tap.is_empty()),
            );
            t.run(a);
            t.attack(x);
            t.phase(A, Step::Main2);
            assert_ne!(x, t.field(A, n));
            assert_eq!(
                t.events
                    .iter()
                    .filter(|e| matches!(
                        e,
                        Event::Scried {
                            player: A,
                            surveil: false,
                            looked: 2,
                            ..
                        }
                    ))
                    .count(),
                2
            );
        }
        "Frenzied Gorespawn" => {
            t.aim = Target::Object(baloth);
            t.cast(c);
            t.attack(bear);
            t.challenge_menace(bear);
            t.phase(B, Step::Main1);
            assert!(t.g.must_attack(baloth));
            assert!(!t.g.must_attack(enemy));
        }
        "Frodo Baggins" => {
            t.submit(Action::cast(c, vec![]));
            t.until(|g| matches!(g.pending(), Decision::PickCards { .. }));
            let x = t.field(A, n);
            t.run(Action::PickCards { cards: vec![x] });
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e,Event::RingTempted{player:A,bearer:Some(id)} if *id==x)));
            t.next();
            t.attack(x);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            assert!(t
                .g
                .clone()
                .submit(B, Action::DeclareBlockers { blocks: vec![] })
                .is_err());
        }
        "Gauntlet of Might" => {
            let remove = hand!("Disenchant");
            let red = add(&mut t, B, Zone::Battlefield, "Raging Goblin");
            let x = field!("Raging Goblin");
            t.check_pt(x, 2, 2);
            let id = t.field(A, "Mountain");
            t.run(Action::ActivateMana {
                source: id,
                index: 0,
                color: None,
            });
            assert_eq!(t.g.player(A).pool.count(Color::R.index()), 2);
            t.check_pt(red, 2, 2);
            t.check_pt(bear, 2, 2);
            t.spell(remove, Target::Object(t.field(A, n)));
            t.check_pt(x, 1, 1);
            t.check_pt(red, 1, 1);
        }
        "Geode Golem" => {
            let commander =
                t.g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
            assert!(t.g.is_commander(commander));
            t.hit(c);
            let x = t.field(A, "Isamaru, Hound of Konda");
            assert!(t.g.is_commander(x));
            assert!(!t.g.obj(t.field(A, "Plains")).tapped);
        }
        "Geode Rager" => {
            let x = hand!("Forest");
            t.play(x);
            t.phase(B, Step::Main1);
            for id in [baloth, enemy, drake] {
                assert!(t.g.must_attack(id));
            }
        }
        "Ghost of Ramirez DePietro" => {
            let x = hand!("Thought Scour");
            assert!(!t.g.can_block(baloth, c));
            assert!(t.g.can_block(enemy, c));
            t.spell(x, Target::Player(A));
            let id =
                *t.g.player(A)
                    .graveyard
                    .iter()
                    .find(|&&i| t.g.obj(i).card.name == "Forest")
                    .unwrap();
            t.aim = Target::Object(id);
            t.hit(c);
            t.held(A, "Forest");
        }
        "Goma Fada Vanguard" => {
            t.aim = Target::Object(enemy);
            t.attack(c);
            assert!(!t.g.can_block(enemy, c));
            assert!(t.g.can_block(baloth, c));
            t.phase(B, Step::Main1);
            assert!(t.g.can_block(enemy, c));
        }
        "Grim Reaper's Sprint" => {
            t.hit(bear);
            assert!(t.g.obj(bear).tapped);
            t.spell(c, Target::Object(bot));
            assert!(!t.g.obj(bear).tapped);
            t.check_pt(bot, 3, 3);
            t.hit(bear);
            t.life(40, 36);
        }
        "Guildpact Greenwalker" => {
            let x = hand!("Runeclaw Bear");
            t.cast(c);
            t.cast(x);
            assert!(t
                .g
                .battlefield
                .iter()
                .any(|&id| t.g.obj(id).card.name == "Runeclaw Bear"
                    && t.g.card_view(id).power == Some(6)));
        }
        "Halo Forager" => {
            let x = grave!("Lightning Strike");
            t.aim = Target::Object(x);
            t.prefer = "pay two";
            t.cast(c);
            assert_eq!(t.count(&t.g.player(A).exile, "Lightning Strike"), 1);
            t.life(37, 40);
        }
        "Hekma Sentinels" => {
            let x = hand!("Faithless Looting");
            t.cast(x);
            assert_eq!(t.hand(A), 0);
            t.dead(A, "Forest");
            t.dead(A, "Wind Drake");
            t.check_pt(c, 4, 5);
            t.phase(B, Step::Main1);
            t.check_pt(c, 2, 3);
        }
        "Hidden Herbalists" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(bot));
            assert_eq!(t.g.player(A).pool.total(), 0);
            t.cast(c);
            assert_eq!(t.g.player(A).pool.total(), 2);
        }
        "Hollow Specter" => {
            t.prefer = "pay two";
            t.hit(c);
            assert_eq!(t.hand(B), 1);
            assert_eq!(t.g.player(B).graveyard.len(), 2);
        }
        "Impetuous Devils" => {
            t.aim = Target::Object(baloth);
            t.attack(c);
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
                        blocks: vec![(baloth, c)]
                    }
                )
                .is_ok());
            t.run(Action::DeclareBlockers {
                blocks: vec![(baloth, c)],
            });
            t.phase(A, Step::Main2);
            t.dead(B, "Rumbling Baloth");
            t.dead(A, n);
        }
        "Incisor Glider" => {
            let x = field!("Phyrexian Crusader");
            let y = field!("Glistener Elf");
            t.attack_group(&[x, y]);
            t.phase(A, Step::Main2);
            assert_eq!(t.g.poison(B), 3);
            t.next();
            t.attack(c);
            t.check_pt(bear, 3, 3);
            t.check_pt(c, 2, 4);
        }
        "Intrepid Outlander" => {
            let x = field!("Rumbling Baloth");
            t.attack_group(&[c, x]);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::RoomEntered { player: A, .. })));
        }
        "Invisible Woman, Sue Storm" => {
            let x = field!("Spider-Man, Hometown Hero");
            let y = hand!("Battlegrowth");
            t.spell(y, Target::Object(x));
            let token = t.token("Wall", 0, 4);
            assert!(t.kw(token, "Defender"));
        }
        "Isperia the Inscrutable" => {
            t.attack(c);
            t.until(|g| matches!(g.pending(), Decision::NameCard { .. }));
            t.run(Action::NameCard {
                name: "Island".into(),
            });
            t.held(A, "Wind Drake");
        }
        "Ixhel, Scion of Atraxa" => {
            let x = field!("Glistener Elf");
            t.attack_group(&[c, x]);
            t.phase(A, Step::End);
            assert_eq!(t.g.poison(B), 3);
            assert_eq!(t.g.player(B).exile.len(), 1);
            let id = t.g.player(B).exile[0];
            t.next();
            assert!(t.granted(A, id));
        }
        "Kheru Spellsnatcher" => {
            let x = add(&mut t, B, Zone::Hand, "Memnite");
            let a = t.legal(
                c,
                |a| matches!(a,Action::Cast{choices,..}if choices.face_down),
            );
            t.run(a);
            let id = *t.g.battlefield.last().unwrap();
            t.phase(B, Step::Main1);
            t.submit(Action::cast(x, vec![]));
            if t.g.pending().player() == Some(B) {
                t.submit(Action::Pass);
            }
            t.activate(id);
            assert_eq!(t.count(&t.g.player(B).exile, "Memnite"), 1);
            let id = t.g.player(B).exile[0];
            t.phase(A, Step::Main1);
            let a = t.legal(id, |a| matches!(a, Action::Cast { .. }));
            t.run(a);
            assert_eq!(t.count(&t.g.battlefield, "Memnite"), 3);
        }
        "Kiyomaro, First to Stand" => {
            t.check_pt(c, 7, 7);
            t.hit(c);
            t.life(47, 33);
            assert!(!t.g.obj(c).tapped);
        }
        "Klauth, Unrivaled Ancient" => {
            t.attack_group(&[c, bear]);
            assert_eq!(t.g.player(A).pool.total(), 6);
            t.phase(A, Step::Main2);
            assert_eq!(t.g.player(A).pool.total(), 6);
        }
        "Knight of the White Orchid" | "Loyal Warhound" => {
            for _ in 0..36 {
                add(&mut t, B, Zone::Battlefield, "Island");
            }
            t.cast(c);
            assert_eq!(t.count(&t.g.battlefield, "Plains"), 7);
            assert_eq!(t.count(&t.g.player(A).library, "Plains"), 4);
        }
        "Lairwatch Giant" => {
            assert!(!t.kw(c, "FirstStrike"));
            t.oppose(&[baloth, enemy]);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            t.run(Action::DeclareBlockers {
                blocks: vec![(c, baloth), (c, enemy)],
            });
            assert!(t.kw(c, "FirstStrike"));
            t.phase(B, Step::Main2);
            t.dead(B, "Memnite");
            t.dead(B, "Rumbling Baloth");
            t.check_pt(c, 5, 3);
            t.phase(A, Step::Main1);
            assert!(!t.kw(c, "FirstStrike"));
        }
        "Latchkey Faerie" => {
            let x = field!("Prickly Boggart");
            t.hit(x);
            let a = t.legal(
                c,
                |a| matches!(a,Action::Cast{choices,..}if choices.alt.is_some()),
            );
            t.run(a);
            t.held(A, "Forest");
        }
        "Lightkeeper of Emeria" => {
            let mut a = Action::cast(c, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.times = 2;
            }
            t.run(a);
            t.life(44, 40);
        }
        "Lone Revenant" => {
            let x = hand!("Murder");
            let y = hand!("Shock");
            t.spell(x, Target::Object(bear));
            t.spell(y, Target::Object(bot));
            t.prefer = "Wind Drake";
            t.hit(c);
            t.held(A, "Wind Drake");
            assert_eq!(t.g.player(A).library.len(), 24);
        }
        "Long River Lurker" => {
            t.aim = Target::Object(bear);
            t.cast(c);
            assert!(!t.g.can_block(baloth, bear));
            t.hit(bear);
            assert_ne!(t.field(A, "Runeclaw Bear"), bear);
        }
        "Ma Chao, Western Warrior" => {
            let x = add(&mut t, B, Zone::Battlefield, n);
            assert!(t.g.can_block(x, c));
            assert!(!t.g.can_block(baloth, c));
            t.attack(c);
            assert!(!t.g.can_block(x, c));
        }
        "Marisi, Breaker of the Coil" => {
            t.hit(bear);
            t.phase(B, Step::Main1);
            for id in [baloth, drake, enemy] {
                assert!(t.g.must_attack(id));
            }
        }
        "Neurok Invisimancer" | "Spider-Man, Hometown Hero" | "Whitewater Naiads" => {
            t.aim = Target::Object(bear);
            assert!(t.g.can_block(baloth, bear));
            t.cast(c);
            assert!(!t.g.can_block(baloth, bear));
            assert!(t.g.can_block(baloth, bot));
            t.phase(B, Step::Main1);
            assert!(t.g.can_block(baloth, bear));
        }
        "Neyali, Suns' Vanguard" => {
            let x = hand!("Raise the Alarm");
            t.cast(x);
            let id = t.tokens("Soldier", 2)[0];
            t.next();
            assert!(!t.kw(id, "DoubleStrike"));
            t.attack(id);
            assert!(!t.kw(t.tokens("Soldier", 2)[1], "DoubleStrike"));
            assert!(t.kw(id, "DoubleStrike"));
            t.phase(A, Step::Main2);
            assert_eq!(t.g.player(A).exile.len(), 1);
            let id = t.g.player(A).exile[0];
            assert!(t.granted(A, id));
            t.life(40, 38);
        }
        "Niv-Mizzet, Guildpact" => {
            let mine = hand!("Terminate");
            let multi = add(&mut t, B, Zone::Hand, "Terminate");
            let mono = add(&mut t, B, Zone::Hand, "Shock");
            add(&mut t, B, Zone::Battlefield, "Swamp");
            add(&mut t, B, Zone::Battlefield, "Mountain");
            field!("Watchwolf");
            t.hit(c);
            t.life(41, 33);
            assert_eq!(t.hand(B), 5);
            let aimed = |spell, id| Action::cast(spell, vec![Target::Object(id)]);
            assert!(t.g.clone().submit(A, aimed(mine, c)).is_ok());
            t.phase(B, Step::Main1);
            assert!(t.g.clone().submit(B, aimed(multi, bear)).is_ok());
            assert!(t.g.clone().submit(B, aimed(mono, c)).is_ok());
            assert!(t.g.clone().submit(B, aimed(multi, c)).is_err());
        }
        "O-Kagachi, Vengeful Kami" => {
            t.oppose(&[enemy]);
            t.phase(A, Step::Main1);
            t.aim = Target::Object(baloth);
            t.hit(c);
            assert_eq!(t.count(&t.g.player(B).exile, "Rumbling Baloth"), 1);
        }
        "Observed Stasis" => {
            t.oppose(&[baloth]);
            if t.g.pending().player() == Some(B) {
                t.submit(Action::Pass);
            }
            t.spell(c, Target::Object(baloth));
            t.held(A, "Forest");
            t.phase(B, Step::Main2);
            t.life(40, 40);
        }
        "Ohabi Caleria" => {
            t.attack(c);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            t.run(Action::DeclareBlockers {
                blocks: vec![(enemy, c)],
            });
            t.phase(A, Step::Main2);
            t.dead(B, "Memnite");
            t.held(A, "Forest");
            assert!(t.g.obj(c).tapped);
            t.phase(B, Step::Upkeep);
            assert!(!t.g.obj(c).tapped);
        }
        "Pack Leader" => {
            let x = field!("Isamaru, Hound of Konda");
            t.check_pt(x, 3, 3);
            t.attack(c);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            t.run(Action::DeclareBlockers {
                blocks: vec![(baloth, c)],
            });
            t.phase(A, Step::Main2);
            t.check_pt(c, 2, 2);
            assert_eq!(t.g.obj(c).damage, 0);
            assert_eq!(t.g.obj(baloth).damage, 2);
        }
        "Passageway Seer" => {
            t.cast(c);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::InitiativeTaken { player: A })));
            t.phase(A, Step::End);
            t.check_pt(t.field(A, n), 3, 3);
        }
        "Pine Walker" => {
            let a = t.legal(
                c,
                |a| matches!(a,Action::Cast{choices,..}if choices.face_down),
            );
            t.run(a);
            let id = *t.g.battlefield.last().unwrap();
            t.next();
            t.hit(id);
            assert!(t.g.obj(id).tapped);
            t.activate(id);
            assert!(!t.g.obj(id).tapped);
            t.check_pt(id, 5, 5);
        }
        "Piru, the Volatile" => {
            t.phase(A, Step::Upkeep);
            t.dead(A, n);
            for id in [bear, bot, baloth, drake, enemy] {
                assert!(!t.g.battlefield.contains(&id));
            }
            t.life(75, 40);
        }
        "Prismwake Merrow" => {
            t.flash_window(c);
            t.aim = Target::Object(bear);
            t.cast(c);
            assert_eq!(t.g.characteristics(bear).colors, vec![Color::R]);
            t.phase(A, Step::Main1);
            assert_eq!(t.g.characteristics(bear).colors, vec![Color::G]);
        }
        "Rafter Demon" => {
            t.hit(bear);
            let a = t.legal(
                c,
                |a| matches!(a,Action::Cast{choices,..}if choices.alt.is_some()),
            );
            t.run(a);
            assert_eq!(t.hand(B), 1);
        }
        "Rage Extractor" => {
            let x = hand!("Porcelain Legionnaire");
            t.cast(x);
            t.life(40, 37);
        }
        "Rasaad yn Bashir" => {
            let x = hand!("Passageway Seer");
            t.cast(x);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::InitiativeTaken { player: A })));
            t.attack(c);
            t.check_pt(c, 0, 6);
            t.check_pt(bear, 2, 4);
            t.phase(A, Step::Main2);
            t.life(40, 34);
        }
        "Reality Smasher" => {
            add(&mut t, B, Zone::Battlefield, "Mountain");
            t.phase(B, Step::Upkeep);
            let x = t.g.player(B).hand[0];
            t.spell(x, Target::Object(c));
            assert_eq!(t.g.obj(c).damage, 0);
            t.dead(B, "Shock");
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::Countered { .. })));
        }
        "Reaper King" => {
            let x = hand!("Field Creeper");
            t.aim = Target::Object(baloth);
            t.cast(x);
            t.dead(B, "Rumbling Baloth");
            t.check_pt(t.field(A, "Field Creeper"), 3, 2);
        }
        "Revenant Patriarch" => {
            t.cast(c);
            t.phase(B, Step::Main1);
            t.until(|g| g.step == Step::BeginCombat || g.step == Step::Main2);
            assert_eq!(t.g.active, B);
            assert_eq!(t.g.step, Step::Main2);
        }
        "Riveteers Ascendancy" => {
            let x = field!("Rumbling Baloth");
            let y = hand!("Village Rites");
            let mut a = Action::cast(y, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.sacrifice = vec![x];
            }
            t.run(a);
            let z = t.field(A, "Walking Corpse");
            assert!(t.g.obj(z).tapped);
        }
        "Royal Decree" => {
            let id = t.field(A, "Swamp");
            t.run(Action::ActivateMana {
                source: id,
                index: 0,
                color: None,
            });
            t.life(39, 40);
        }
        "Ruhan of the Fomori" => {
            t.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
            assert!(t
                .g
                .clone()
                .submit(A, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
            t.hit(c);
            t.life(40, 33);
        }
        "Seizures" => {
            t.spell(c, Target::Object(baloth));
            t.oppose(&[baloth]);
            t.life(40, 37);
        }
        "Serra Bestiary" => {
            let x = hand!("Stone Rain");
            let land = t.field(A, "Plains");
            t.spell(c, Target::Object(bear));
            t.spell(x, Target::Object(land));
            t.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
            let attack = |x| Action::DeclareAttackers {
                attackers: vec![(x, Target::Player(B))],
            };
            assert!(t.g.clone().submit(A, attack(bear)).is_err());
            assert!(t.g.clone().submit(A, attack(bot)).is_ok());
            t.phase(A, Step::Upkeep);
            t.dead(A, n);
        }
        "Shyft" => {
            t.phase(A, Step::Upkeep);
            assert_eq!(t.g.characteristics(c).colors, vec![Color::R]);
            t.phase(B, Step::Main1);
            assert_eq!(t.g.characteristics(c).colors, vec![Color::R]);
        }
        "Smoke Bomb" => {
            t.flash_window(c);
            t.cast(c);
            t.aim = Target::Object(bear);
            t.phase(A, Step::Upkeep);
            t.dead(A, n);
            assert!(!t.g.can_block(baloth, bear));
            assert!(t.g.can_block(baloth, bot));
        }
        "Smuggler's Buggy" => {
            let x = field!("Rumbling Baloth");
            t.prefer = "Wind Drake";
            t.cast(c);
            let id = t.field(A, n);
            assert_eq!(t.count(&t.g.player(A).exile, "Wind Drake"), 1);
            t.next();
            let mut a = t.legal(id, |a| matches!(a, Action::Activate { .. }));
            if let Action::Activate { choices, .. } = &mut a {
                choices.tap = vec![x];
            }
            t.run(a);
            t.hit(id);
            t.field(A, "Wind Drake");
            t.held(A, n);
        }
        "Snooping Page" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(baloth));
            assert!(!t.g.can_block(enemy, c));
            t.hit(c);
            t.life(39, 38);
            t.held(A, "Forest");
        }
        "Sosuke, Son of Seshiro" => {
            t.attack(c);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            t.run(Action::DeclareBlockers {
                blocks: vec![(baloth, c)],
            });
            t.phase(A, Step::Main2);
            t.dead(B, "Rumbling Baloth");
        }
        "Squealing Devil" => {
            t.prefer = "pay two";
            t.aim = Target::Object(bear);
            t.cast(c);
            t.check_pt(bear, 4, 2);
            t.dead(A, n);
        }
        "Starlit Soothsayer" => {
            let x = hand!("Shock");
            t.spell(x, Target::Player(A));
            t.phase(A, Step::End);
            t.sight(true, 1);
        }
        "Su-Chi Cave Guard" => {
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            assert_eq!(t.g.player(A).pool.total(), 8);
            t.phase(A, Step::Main2);
            assert_eq!(t.g.player(A).pool.total(), 8);
        }
        "Sunken City" => {
            t.check_pt(drake, 3, 3);
            t.phase(A, Step::Upkeep);
            t.dead(A, n);
            t.check_pt(drake, 2, 2);
        }
        "Sunstar Expansionist" => {
            for _ in 0..36 {
                add(&mut t, B, Zone::Battlefield, "Island");
            }
            let x = hand!("Forest");
            t.cast(c);
            t.tokens("Lander", 1);
            t.play(x);
            t.check_pt(t.field(A, n), 3, 3);
        }
        "Szarel, Genesis Shepherd" => {
            let x = hand!("Village Rites");
            let mut a = Action::cast(x, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.sacrifice = vec![bot];
            }
            t.aim = Target::Object(bear);
            t.run(a);
            t.check_pt(bear, 4, 4);
        }
        "Tainted Adversary" => {
            t.prefer = "pay two";
            t.cast(c);
            t.check_pt(t.field(A, n), 4, 5);
            for x in t.tokens("Zombie", 4) {
                t.check_pt(x, 2, 2);
                assert!(t.kw(x, "Decayed"));
            }
        }
        "Taj-Nar Swordsmith" => {
            add(&mut t, A, Zone::Library, "Bonesplitter");
            t.prefer = "pay two";
            t.cast(c);
            t.field(A, "Bonesplitter");
        }
        "Taniwha" => {
            t.phase(A, Step::Upkeep);
            assert!(t.g.is_phased_out(c));
            t.phase(B, Step::Main1);
            t.phase(A, Step::Upkeep);
            assert!(!t.g.is_phased_out(c));
            assert_eq!(t.g.phased_out_of(A).len(), 36);
            assert!(t.g.phased_out_of(B).is_empty());
        }
        "Teferi's Veil" => {
            t.hit(bear);
            assert!(t.g.is_phased_out(bear));
            assert!(!t.g.is_phased_out(bot));
            t.next();
            assert!(!t.g.is_phased_out(bear));
        }
        "Tesak, Judith's Hellhound" => {
            t.attack_group(&[c, bear]);
            assert_eq!(t.g.player(A).pool.count(Color::R.index()), 2);
        }
        "Teysa, Envoy of Ghosts" => {
            t.oppose(&[baloth]);
            t.phase(B, Step::Main2);
            t.life(36, 40);
            t.dead(B, "Rumbling Baloth");
            let x = t.token("Spirit", 1, 1);
            assert!(t.kw(x, "Flying"));
        }
        "The Key to the Vault" => {
            t.equip(c, bear);
            t.prefer = "Wind Drake";
            t.hit(bear);
            t.field(A, "Wind Drake");
            assert_eq!(t.g.player(A).library.len(), 24);
        }
        "Thousand Winds" => {
            t.hit(bear);
            assert!(t.g.obj(bear).tapped);
            t.turn_up(c);
            t.held(A, "Runeclaw Bear");
            t.check_pt(bot, 1, 1);
        }
        "Thunderbolts Conspiracy" => {
            let id = field!("A.I.M. Bot");
            let kill = hand!("Murder");
            t.flash_window(c);
            t.cast(c);
            t.phase(A, Step::Main1);
            t.spell(kill, Target::Object(id));
            let x = t.field(A, "A.I.M. Bot");
            assert!(t.g.characteristics(x).types.has_subtype("Hero"));
            assert_eq!(t.g.obj(x).counters.values().sum::<i32>(), 1);
        }
        "Ticket Tortoise" => {
            for _ in 0..36 {
                add(&mut t, B, Zone::Battlefield, "Island");
            }
            t.cast(c);
            t.tokens("Treasure", 1);
        }
        "Tokka & Rahzar, Terrible Twos" => {
            let x = hand!("Frogmite");
            t.cast(x);
            t.life(37, 40);
            t.attack(c);
            t.challenge_menace(c);
        }
        "Tomik, Wielder of Law" => {
            t.oppose(&[baloth, enemy]);
            t.life(40, 37);
            t.held(A, "Forest");
        }
        "Tyrant of Valakut" => {
            let x = hand!("Memnite");
            t.cast(x);
            let a = t.legal(
                c,
                |a| matches!(a,Action::Cast{choices,..}if choices.alt.is_some()),
            );
            t.run(a);
            t.life(40, 37);
        }
        "Unblinking Bleb" => {
            t.turn_up(c);
            t.sight(false, 2);
        }
        "Unquenchable Thirst" => {
            field!("Desert");
            t.spell(c, Target::Object(baloth));
            assert!(t.g.obj(baloth).tapped);
            t.phase(B, Step::Main1);
            assert!(t.g.obj(baloth).tapped);
        }
        "Valley Questcaller" => {
            let x = hand!("Hare Apparent");
            t.cast(x);
            t.sight(false, 1);
            t.check_pt(t.field(A, "Hare Apparent"), 3, 3);
            t.check_pt(bear, 2, 2);
        }
        "Vanguard of the Restless" => {
            let y = hand!("Accursed Spirit");
            let commander =
                t.g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
            t.cast(commander);
            let x = t.field(A, "Isamaru, Hound of Konda");
            assert!(t.g.is_commander(x));
            t.cast(y);
            let id = t.field(A, n);
            t.check_pt(id, 3, 3);
            t.check_pt(t.field(A, "Accursed Spirit"), 4, 3);
        }
        "Velukan Dragon" => {
            t.attack(c);
            let roll = t
                .events
                .iter()
                .find_map(|e| {
                    if let Event::DiceRolled {
                        player: A,
                        sides: 6,
                        result,
                    } = e
                    {
                        Some(*result)
                    } else {
                        None
                    }
                })
                .unwrap();
            t.check_pt(c, 5 + roll - 1, 5);
        }
        "Vengeful Pharaoh" => {
            t.aim = Target::Object(baloth);
            t.oppose(&[baloth]);
            t.phase(B, Step::Main2);
            t.life(36, 40);
            t.dead(B, "Rumbling Baloth");
            assert_eq!(t.g.obj(*t.g.player(A).library.last().unwrap()).card.name, n);
        }
        "Verdeloth the Ancient" => {
            let tree = field!("Redwood Treefolk");
            let kill = hand!("Murder");
            let mut a = Action::cast(c, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.x = 2;
                choices.kicked = true;
            }
            t.run(a);
            for x in t.tokens("Saproling", 2) {
                t.check_pt(x, 2, 2);
            }
            let id = t.field(A, n);
            t.check_pt(id, 4, 7);
            t.check_pt(tree, 4, 7);
            t.check_pt(bear, 2, 2);
            t.spell(kill, Target::Object(id));
            t.check_pt(tree, 3, 6);
            for x in t.tokens("Saproling", 2) {
                t.check_pt(x, 1, 1);
            }
        }
        "Vraska's Conquistador" => {
            field!("Vraska, Swarm's Eminence");
            t.attack(c);
            t.life(42, 38);
        }
        "W'Kabi, Shield of the Nation" => {
            field!("Thran Dynamo");
            let commander =
                t.g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
            t.cast(commander);
            let x = t.field(A, "Isamaru, Hound of Konda");
            assert!(t.g.is_commander(x));
            t.next();
            t.attack(x);
            let id = t.token("Rhino", 4, 4);
            assert!(t.kw(id, "Trample"));
        }
        "War's Toll" => {
            let y = add(&mut t, B, Zone::Battlefield, "Island");
            let z = add(&mut t, B, Zone::Battlefield, "Forest");
            let x = t.field(B, "Island");
            assert_ne!(x, y);
            t.phase(B, Step::Main1);
            t.run(Action::ActivateMana {
                source: x,
                index: 0,
                color: None,
            });
            assert!(t.g.obj(y).tapped);
            assert_eq!(t.g.obj(z).tapped, true);
            assert!(!t.g.obj(t.field(A, "Island")).tapped);
        }
        "We Ride at Dawn" => {
            let white = field!("Savannah Lions");
            let commander =
                t.g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
            let mut a = Action::cast(commander, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.convoke_keep = vec![bear, bot];
            }
            t.run(a);
            assert!(t.g.obj(white).tapped);
            let x = t.field(A, "Isamaru, Hound of Konda");
            assert!(t.g.is_commander(x));
            t.next();
            t.attack(x);
            t.token("Mercenary", 1, 1);
        }
        "Wildborn Preserver" => {
            let x = hand!("Memnite");
            t.flash_window(c);
            t.cast(c);
            t.phase(A, Step::Main1);
            t.prefer = "pay two";
            t.cast(x);
            t.check_pt(t.field(A, n), 4, 4);
        }
        "Wintermoor Commander" => {
            let id = field!("Silverblade Paladin");
            t.aim = Target::Object(id);
            t.attack(c);
            assert!(t.kw(id, "Indestructible"));
            t.check_pt(c, 2, 2);
            t.phase(B, Step::Main1);
            assert!(!t.kw(id, "Indestructible"));
        }
        "Wumpus Aberration" => {
            add(&mut t, B, Zone::Hand, "Walking Corpse");
            t.cast(c);
            t.field(B, "Walking Corpse");
            t.field(A, n);
        }
        "Wurmwall Sweeper" => {
            let x = field!("Rumbling Baloth");
            t.cast(c);
            t.sight(true, 2);
            let id = t.field(A, n);
            assert!(!t.g.is_creature(id));
            let mut a = t.legal(id, |a| matches!(a, Action::Activate { .. }));
            if let Action::Activate { choices, .. } = &mut a {
                choices.cost_picks = vec![vec![x]];
            }
            t.run(a);
            assert!(t.g.obj(x).tapped);
            t.check_pt(id, 2, 2);
            assert!(t.kw(id, "Flying"));
        }
        "Boneyard Aberration" => {
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            assert_eq!(
                t.count(&t.g.player(A).graveyard, "Reassembling Skeleton"),
                3
            );
        }
        "Expedition Supplier" => {
            let x = hand!("Elite Vanguard");
            let y = hand!("Elite Vanguard");
            t.cast(x);
            t.field(A, "Utility Knife");
            t.cast(y);
            assert_eq!(t.count(&t.g.battlefield, "Utility Knife"), 1);
        }
        "Gixian Recycler" => {
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            assert_eq!(t.count(&t.g.player(A).graveyard, n), 2);
        }
        "Hangarback Assembler" => {
            t.cast(c);
            let id = t.field(A, "Hangarback Walker");
            t.check_pt(id, 1, 1);
        }
        "Infestation" => {
            field!("Glorious Anthem");
            add(&mut t, B, Zone::Battlefield, "Glorious Anthem");
            t.cast(c);
            t.field(A, "Blowfly Infestation");
            for x in [bear, bot, baloth, enemy, drake, t.field(A, n)] {
                assert_eq!(t.g.obj(x).counters.values().sum::<i32>(), 1);
            }
            t.check_pt(bear, 2, 2);
            t.check_pt(baloth, 4, 4);
        }
        "Kari Zev, Crew of Two" => {
            t.cast(c);
            let id = t.field(A, n);
            t.attack(id);
            let monkey = t.field(A, "Ragavan, Nimble Pilferer");
            assert!(t.g.obj(monkey).tapped);
            t.challenge_menace(id);
            t.phase(A, Step::Main2);
            t.life(40, 35);
            t.phase(A, Step::End);
            t.held(A, "Ragavan, Nimble Pilferer");
        }
        "Kwia Vigorbloom" => {
            let x = hand!("Revitalize");
            t.hit(c);
            t.life(46, 34);
            assert!(!t.g.obj(c).tapped);
            t.field(A, "Lotus Token");
            t.cast(x);
            t.life(49, 34);
            assert_eq!(t.army(A).len(), 1);
        }
        "Mitotic Ultimus" => {
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            assert_eq!(t.count(&t.g.battlefield, "Mitotic Slime"), 2);
        }
        "Nacatl War-Pride" => {
            t.attack(c);
            let ids = t.army(A);
            assert_eq!(ids.len(), 3);
            for &x in &ids {
                assert!(t.g.obj(x).tapped);
                t.check_pt(x, 3, 3);
            }
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            t.run(Action::DeclareBlockers {
                blocks: vec![(baloth, ids[0]), (enemy, ids[1]), (drake, ids[2])],
            });
            t.phase(A, Step::Main2);
            t.life(40, 37);
            t.phase(A, Step::End);
            assert!(t.army(A).is_empty());
        }
        "Perforator Crocodile" => {
            t.cast(c);
            t.check_pt(baloth, 2, 2);
            t.dead(B, "Wind Drake");
            t.dead(B, "Memnite");
        }
        "Prowling Geistcatcher" => {
            let raise = hand!("Raise the Alarm");
            let sacrifice = hand!("Village Rites");
            let x = hand!("Village Rites");
            let y = hand!("Murder");
            let mut a = Action::cast(x, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.sacrifice = vec![bot];
            }
            t.run(a);
            assert_eq!(t.count(&t.g.player(A).exile, "Memnite"), 1);
            t.check_pt(c, 2, 4);
            assert!(t.g.obj(c).counters.is_empty());

            t.cast(raise);
            let token = t.tokens("Soldier", 2)[0];
            let mut a = Action::cast(sacrifice, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.sacrifice = vec![token];
            }
            t.run(a);
            assert!(!t.g.battlefield.contains(&token));
            t.tokens("Soldier", 1);
            t.check_pt(c, 3, 5);
            assert_eq!(t.g.obj(c).counters.values().sum::<i32>(), 1);
            t.spell(y, Target::Object(c));
            t.field(A, "Memnite");
            t.tokens("Soldier", 1);
        }
        "Slimefoot, Thallid Transplant" => {
            let x = hand!("Forest");
            t.play(x);
            assert_eq!(t.hand(A), 1);
            assert!([
                "Deathbloom Thallid",
                "Deathbonnet Sprout",
                "Rhizome Lurcher",
                "Spore Crawler",
                "Sporecrown Thallid",
                "Sporemound",
                "Swarm Shambler",
                "Thallid Omnivore",
                "Thallid Soothsayer",
                "Yavimaya Sapherd",
                "Fungal Plots",
                "Verdant Force",
                "Verdant Embrace",
                "Spore Swarm",
                "Saproling Migration"
            ]
            .contains(&t.g.obj(t.g.player(A).hand[0]).card.name.as_str()));
        }
        "Smog Smasher" => {
            t.aim = Target::Object(bear);
            t.attack(c);
            t.challenge_menace(c);
            t.phase(A, Step::Main2);
            assert_eq!(t.count(&t.g.player(A).exile, "Runeclaw Bear"), 1);
        }
        "Swarm Saboteur" => {
            t.hit(c);
            t.held(A, "Virus Beetle");
        }
        "Tireless Angler" => {
            let x = hand!("Island");
            t.play(x);
            assert_eq!(t.hand(A), 1);
            assert!([
                "Fleet Swallower",
                "Moat Piranhas",
                "Mystic Skyfish",
                "Nadir Kraken",
                "Pouncing Shoreshark",
                "Sea-Dasher Octopus",
                "Spined Megalodon",
                "Stinging Lionfish",
                "Voracious Greatshark",
                "Archipelagore",
                "Serpent of Yawning Depths",
                "Wormhole Serpent",
                "Sigiled Starfish",
                "Riptide Turtle",
                "Ruin Crab"
            ]
            .contains(&t.g.obj(t.g.player(A).hand[0]).card.name.as_str()));
        }
        "Toralf's Disciple" => {
            t.cast(c);
            let id = t.field(A, n);
            t.attack(id);
            assert_eq!(t.count(&t.g.player(A).library, "Lightning Bolt"), 4);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::Shuffled { player: A })));
        }
        "Xander's Wake" => {
            let x = hand!("Shock");
            t.spell(x, Target::Object(bot));
            assert_eq!(t.hand(A), 1);
            assert!([
                "Acquisitions Expert",
                "Asylum Visitor",
                "Blade Juggler",
                "Bloodthirsty Aerialist",
                "Boneclad Necromancer",
                "Hoard Robber",
                "Malakir Blood-Priest",
                "Malakir Cullblade",
                "Morbid Opportunist",
                "Slaughter Specialist",
                "Tavern Swindler",
                "Thieves' Guild Enforcer",
                "Tithebearer Giant",
                "Vengeful Warchief",
                "Yuan-Ti Fang-Blade"
            ]
            .contains(&t.g.obj(t.g.player(A).hand[0]).card.name.as_str()));
        }
        "Kediss, Emberclaw Familiar" => {
            let commander =
                t.g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
            t.cast(commander);
            let x = t.field(A, "Isamaru, Hound of Konda");
            assert!(t.g.is_commander(x));
            t.next();
            t.hit(x);
            t.life(40, 38);
            assert_eq!(t.g.player(PlayerId(2)).life, 38);
        }
        "Patchplate Resolute" => {
            let x = hand!("Walking Corpse");
            let y = hand!("Wind Drake");
            t.cast(c);
            t.cast(y);
            t.check_pt(t.field(A, "Wind Drake"), 3, 3);
            t.cast(x);
            t.check_pt(t.field(A, "Walking Corpse"), 2, 2);
        }
        "Seething Skitter-Priest" => {
            let x = hand!("Murder");
            t.cast(c);
            t.spell(x, Target::Object(bear));
            t.token("Mite", 1, 1);
        }
        "Rocket-Powered Goblin Glider" => {
            let x = hand!("Faithless Looting");
            t.prefer = "Rocket-Powered Goblin Glider";
            t.cast(x);
            let id =
                *t.g.player(A)
                    .graveyard
                    .iter()
                    .find(|&&id| t.g.obj(id).card.name == n)
                    .unwrap();
            let a = t.legal(id, |a| matches!(a, Action::Cast { .. }));
            t.aim = Target::Object(bear);
            t.run(a);
            assert_eq!(t.g.obj(t.field(A, n)).attached_to, Some(bear));
            t.check_pt(bear, 4, 2);
            assert!(t.kw(bear, "Flying") && t.kw(bear, "Haste"));
        }
        "Gut, Fanatical Priestess" => {
            t.aim = Target::Object(bear);
            let mut loss = t.clone();
            loss.cast(c);
            loss.dead(A, "Runeclaw Bear");
            assert_eq!(loss.g.obj(baloth).damage, 2);

            // Win the fight and specialize using each of the five basic land types.
            t.submit(Action::cast(c, vec![]));
            t.until(|g| matches!(g.pending(), Decision::PickTargets {options, ..}
                if options.contains(&Target::Object(enemy))));
            t.run(Action::PickTargets { targets: vec![Target::Object(enemy)] });
            assert_eq!(t.g.obj(bear).damage, 1);
            assert_eq!(t.count(&t.g.player(B).exile, "Memnite"), 1);
            let id = t.field(A, n);
            for (code, land, copies, size, ability) in [
                ("W", "Plains", 2, 2, "Haste"),
                ("U", "Island", 1, 3, "Flying"),
                ("B", "Swamp", 1, 4, "Menace"),
                ("R", "Mountain", 1, 1, "DoubleStrike"),
                ("G", "Forest", 1, 5, "Trample"),
            ] {
                let mut h = t.clone();
                h.g.create_card(A, db.get(land).unwrap(), Zone::Hand);
                h.g.refresh();
                h.activate(id);
                h.dead(A, land);
                let face = practice::specialized(&h.g.obj(id).card.name).unwrap();
                assert_eq!(face.base, n);
                assert_eq!(face.state, format!("Specialize{code}"));
                assert!(face.zh.chars().any(|c| ('一'..='龥').contains(&c)));
                h.check_pt(id, 5, 4);
                let tokens = h.army(A);
                assert_eq!(tokens.len(), copies, "{code}");
                for x in tokens {
                    assert_eq!(h.g.obj(x).card.name, "Memnite");
                    h.check_pt(x, size, size);
                    assert!(h.kw(x, "Haste") && h.kw(x, ability), "{code}");
                }
                h.phase(A, Step::End);
                assert!(h.army(A).is_empty());
            }
        }
        "Eccentric Apprentice" => {
            t.cast(c);
            assert!(t.events.iter().any(|e| matches!(
                e,
                Event::RoomEntered {
                    player: A,
                    room: 0,
                    ..
                }
            )));
        }
        "Crazed Firecat" => {
            let ids = [c, hand!(n), hand!(n)];
            let mut wins = 0;
            for (i, id) in ids.into_iter().enumerate() {
                if i > 0 {
                    t.next();
                }
                let start = t.events.len();
                t.cast(id);
                let flips = t.events[start..]
                    .iter()
                    .filter_map(|e| {
                        if let Event::CoinFlipped { player: A, won, .. } = e {
                            Some(*won)
                        } else {
                            None
                        }
                    })
                    .collect::<Vec<_>>();
                assert_eq!(flips.last(), Some(&false));
                assert!(flips[..flips.len() - 1].iter().all(|w| *w));
                let id =
                    *t.g.battlefield
                        .iter()
                        .rev()
                        .find(|&&x| t.g.obj(x).card.name == n)
                        .unwrap();
                let count = flips.len() as i32 - 1;
                t.check_pt(id, 4 + count, 4 + count);
                wins += count;
            }
            assert!(wins > 0);
        }
        "Stronghold Arena" => {
            let mut a = Action::cast(c, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.kicked = true;
                choices.optional_costs = vec![0];
            }
            t.run(a);
            t.life(46, 40);
            t.hit(bear);
            t.held(A, "Forest");
            t.next();
            t.hit(bear);
            t.held(A, "Shock");
            t.life(45, 36);
        }
        "Tomakul Phoenix" => {
            let x = hand!("Murder");
            t.check_pt(c, 2, 2);
            t.spell(x, Target::Object(c));
            t.dead(A, n);
            t.phase(A, Step::BeginCombat);
            let id = t.field(A, n);
            t.check_pt(id, 4, 4);
            t.hit(id);
            t.life(40, 36);
        }
        "Kevin, Questing Dragon" => {
            let x = t.field(B, "Island");
            t.hit(c);
            t.life(40, 32);
            assert_eq!(t.g.obj(x).controller, A);
            assert!(!t.g.obj(x).tapped);
        }
        "Captain James T. Kirk" => {
            t.submit(Action::cast(c, vec![]));
            t.until(|g| matches!(g.pending(), Decision::PickOptions { .. }));
            t.run(Action::PickOptions { picks: vec![1, 2] });
            t.token("Officer", 2, 1);
            t.check_pt(bear, 3, 2);
            t.next();
            t.check_pt(bear, 2, 2);
            let id = t.field(A, n);
            t.attack(id);
            t.held(A, "Wind Drake");
        }
        "Questing Beast" => {
            let y = add(&mut t, B, Zone::Hand, "Vraska, Swarm's Eminence");
            for _ in 0..4 {
                add(&mut t, B, Zone::Battlefield, "Forest");
            }
            t.phase(B, Step::Main1);
            t.cast(y);
            t.phase(A, Step::Main1);
            t.cast(c);
            let id = t.field(A, n);
            t.attack(id);
            assert!(!t.g.can_block(enemy, id));
            assert!(t.g.can_block(baloth, id));
            assert!(!t.g.obj(id).tapped);
            t.phase(A, Step::Main2);
            t.life(40, 36);
            let v = t.field(B, "Vraska, Swarm's Eminence");
            assert_eq!(t.g.obj(v).counters.values().sum::<i32>(), 1);
        }
        "Ambassador Blorpityblorpboop" => {
            let mut skip = t.clone();
            skip.cast(c);
            assert_eq!(skip.g.tickets_of(A), 3);
            let id = sticker211::attach(&mut t.g, c, bear, true);
            t.check_pt(bear, 2, 7);
            t.check_pt(id, 3, 3);
            t.until(|g| matches!(g.pending(), Decision::PickOptions {purpose:Purpose::Optional, ..}));
            assert_eq!(t.g.step, Step::BeginCombat);
            let mut no = t.clone();
            no.run(Action::yes(false));
            no.check_pt(id, 3, 3);
            t.run(Action::yes(true));
            t.check_pt(id, 2, 7);
            t.phase(A, Step::Main2);
            t.check_pt(id, 2, 7);
        }
        "Clandestine Chameleon" => {
            let mut skip = t.clone();
            skip.cast(c);
            assert_eq!(skip.g.tickets_of(A), 2);
            sticker211::copy_ability(&mut t.g, c, bear);
        }
        "Bat Colony" => {
            let x = hand!("Promising Vein");
            t.cast(c);
            for id in t.tokens("Bat", 2) {
                t.check_pt(id, 1, 1);
                assert!(t.kw(id, "Flying"));
            }
            t.aim = Target::Object(bear);
            t.play(x);
            t.check_pt(bear, 3, 3);
        }
        "Construction Arsonist" => {
            let x = hand!("Opt");
            t.cast(c);
            t.cast(x);
            t.life(40, 38);
            t.check_pt(t.field(A, n), 4, 4);
            t.phase(B, Step::Main1);
            t.check_pt(t.field(A, n), 2, 2);
        }
        "Mirror-Shield Hoplite" => {
            let x = hand!("Boon-Bringer Valkyrie");
            let y = hand!("Chomping Kavu");
            t.aim = Target::Object(bear);
            t.cast(x);
            t.check_pt(bear, 4, 4);
            assert!(t.kw(bear, "Flying"));
            t.cast(y);
            t.check_pt(bear, 5, 5);
        }
        "Virtual Assistant" => {
            let x = hand!("Heroic Teamwork");
            let mut a = Action::cast(x, vec![Target::Object(bear)]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.optional_costs = vec![0];
                choices.tap = vec![bot, bear];
            }
            t.run(a);
            assert!(t.g.obj(bear).tapped && t.g.obj(bot).tapped);
            let id = t.token("Robot", 1, 1);
            assert!(t.kw(id, "Flying"));
        }
        "Flitting Guerrilla" => {
            let x = hand!("Murder");
            t.prefer = "Walking Corpse";
            t.spell(x, Target::Object(c));
            assert_eq!(t.g.player(B).library.len(), 23);
            assert_eq!(t.count(&t.g.player(A).exile, n), 1);
            assert_eq!(t.g.player(A).library.len(), 24);
        }
        "Gluttonous Hellkite" => {
            let mut spell = Action::cast(c, vec![]);
            if let Action::Cast { choices, .. } = &mut spell {
                choices.x = 1;
            }
            t.submit(spell);
            assert_eq!(t.g.stack.len(), 2);
            t.until(|g| g.stack.len() == 1 && matches!(g.pending(), Decision::Priority { .. }));
            for p in [A, B] {
                assert_eq!(
                    t.events
                        .iter()
                        .filter(|ev| matches!(ev,Event::Sacrificed{player,..}if *player==p))
                        .count(),
                    1
                );
            }
            assert_eq!(t.g.player(A).graveyard.len(), 3);
            assert_eq!(t.g.player(B).graveyard.len(), 2);
            t.until(ready);
            let id = t.field(A, n);
            assert_eq!(
                t.g.obj(id)
                    .counters
                    .get(&mtg_engine::card::CounterKind::P1P1),
                Some(&4)
            );
            t.check_pt(id, 7, 7);
        }
        "Hateful Eidolon" => {
            let kill = hand!("Murder");
            let y = hand!("Pacifism");
            t.spell(y, Target::Object(bear));
            t.spell(kill, Target::Object(bear));
            t.held(A, "Forest");
            assert_eq!(t.hand(A), 1);
        }
        "Iname, Death Aspect" => {
            add(&mut t, A, Zone::Library, "Accursed Spirit");
            t.cast(c);
            t.dead(A, "Accursed Spirit");
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::Shuffled { player: A })));
        }
        "Kassandra, Eagle Bearer" => {
            let sword = field!("Umezawa\u{27}s Jitte");
            t.cast(c);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::Shuffled { player: A })));
            let id = t.field(A, n);
            t.equip(sword, id);
            let before = t.hand(A);
            let top = *t.g.player(A).library.last().unwrap();
            t.hit(id);
            t.life(40, 38);
            assert_eq!(t.hand(A), before + 1);
            assert!(t
                .g
                .player(A)
                .hand
                .iter()
                .any(|&x| t.g.obj(x).moved_from == Some(top)));
        }
        "Kraven the Hunter" => {
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(baloth));
            t.held(A, "Forest");
            t.check_pt(c, 5, 4);
        }
        "Nils, Discipline Enforcer" => {
            t.until(|g| {
                matches!(
                    g.pending(),
                    Decision::PickTargets {
                        purpose: Purpose::TriggerTargets,
                        ..
                    }
                )
            });
            let targets = |a, b| Action::PickTargets {
                targets: vec![Target::Object(a), Target::Object(b)],
            };
            assert!(t.g.clone().submit(A, targets(bear, bot)).is_err());
            t.run(targets(bear, enemy));
            t.check_pt(bear, 3, 3);
            t.check_pt(enemy, 2, 2);
            t.check_pt(bot, 1, 1);
            t.check_pt(drake, 2, 2);
        }
        "Onyx Talisman" => {
            let x = hand!("Walking Corpse");
            t.hit(bear);
            t.aim = Target::Object(bear);
            t.cast(x);
            assert!(!t.g.obj(bear).tapped);
            assert!(
                t.g.battlefield
                    .iter()
                    .filter(|&&id| t.g.obj(id).controller == A && t.g.obj(id).tapped)
                    .count()
                    >= 5
            );
        }
        "Phytotitan" => {
            let kill = hand!("Murder");
            t.spell(kill, Target::Object(c));
            t.phase(B, Step::Upkeep);
            t.dead(A, n);
            t.phase(A, Step::Upkeep);
            let id = t.field(A, n);
            assert!(t.g.obj(id).tapped);
        }
        "Pollywog Symbiote" => {
            let mut fixture=mtg_engine::CardDb::from_texts(["Name:Test Mutating Beast\nManaCost:3 G\nTypes:Creature Beast\nPT:3/4\nK:Mutate:1 G"]);
            let fixture = fixture.get("Test Mutating Beast").unwrap();
            let x = t.g.create_card(A, fixture, Zone::Hand);
            t.g.refresh();
            let spent = |g: &Game| {
                g.battlefield
                    .iter()
                    .filter(|&&id| g.obj(id).controller == A && g.obj(id).tapped)
                    .count()
            };
            let m = spent(&t.g);
            t.cast(x);
            assert_eq!(spent(&t.g), m + 3);
            t.dead(A, "Forest");
            assert_eq!(t.hand(A), 0);
        }
        "Rith, Liberated Primeval" => {
            let x = hand!("Lightning Bolt");
            t.spell(x, Target::Object(drake));
            t.dead(B, "Wind Drake");
            t.phase(A, Step::End);
            let x = t.token("Dragon", 4, 4);
            assert!(t.kw(x, "Flying"));
        }
        "Runed Crown" => {
            let mut fixture = mtg_engine::CardDb::from_texts([
                "Name:Test Rune\nManaCost:1 W\nTypes:Enchantment Aura Rune\nK:Enchant:Permanent",
            ]);
            let fixture = fixture.get("Test Rune").unwrap();
            let _x = t.g.create_card(A, fixture, Zone::Graveyard);
            t.g.refresh();
            t.cast(c);
            let id = t.field(A, n);
            let x = t.field(A, "Test Rune");
            assert_eq!(t.g.obj(x).attached_to, Some(id));
            t.equip(id, bear);
            t.check_pt(bear, 3, 3);
        }
        "Satoru, the Infiltrator" => {
            let x = hand!("Momentary Blink");
            t.spell(x, Target::Object(bear));
            t.held(A, "Forest");
            let x = t.field(A, "Runeclaw Bear");
            assert_ne!(x, bear);
        }
        "The Ash Lizard" => {
            field!("Seedguide Ash");
            t.attack(c);
            let ids: Vec<_> =
                t.g.battlefield
                    .iter()
                    .copied()
                    .filter(|&x| t.g.obj(x).token_card && t.g.obj(x).controller == A)
                    .collect();
            assert_eq!(ids.len(), 1);
            let x = ids[0];
            let obj = t.g.obj(x);
            assert!(matches!(
                obj.card.name.as_str(),
                "Ash Zealot"
                    | "Bog-Strider Ash"
                    | "Grotag Thrasher"
                    | "Seedguide Ash"
                    | "Unstoppable Ash"
                    | "Viashino Warrior"
            ));
            let (p, d) = obj.card.pt.unwrap();
            t.check_pt(x, p + 2, d + 2);
        }
        "Unnatural Growth" => {
            t.phase(A, Step::BeginCombat);
            t.check_pt(bear, 4, 4);
            t.check_pt(bot, 2, 2);
            t.check_pt(baloth, 4, 4);
            t.phase(B, Step::Main1);
            t.check_pt(bear, 2, 2);
            t.phase(B, Step::BeginCombat);
            t.check_pt(bear, 4, 4);
            t.check_pt(baloth, 4, 4);
        }
        "Whiplash, Vengeful Engineer" => {
            let x = field!("Bonesplitter");
            t.equip(x, c);
            t.next();
            t.attack(c);
            t.life(41, 39);
        }
        "Green Slime" => {
            let x = add(&mut t, B, Zone::Battlefield, "Bonesplitter");
            t.phase(B, Step::Main1);
            let a = t.legal(x, |a| matches!(a, Action::Activate { .. }));
            t.submit(a);
            t.until(|g| matches!(g.pending(), Decision::Priority { player: A }));
            assert_eq!(t.g.stack.len(), 1);
            t.cast(c);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e,Event::AbilityCountered{source} if *source==x)));
            t.dead(B, "Bonesplitter");
            t.field(A, n);
        }
        "Baeloth Barrityl, Entertainer" => {
            t.phase(B, Step::Main1);
            assert!(t.g.must_attack(enemy));
            assert!(!t.g.must_attack(baloth));
            t.oppose(&[enemy]);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            t.run(Action::DeclareBlockers {
                blocks: vec![(bear, enemy)],
            });
            t.phase(B, Step::Main2);
            t.dead(B, "Memnite");
            t.tokens("Treasure", 1);
        }
        "Mana Web" => {
            let x = add(&mut t, B, Zone::Hand, "Opt");
            let y = add(&mut t, B, Zone::Battlefield, "Island");
            let z = add(&mut t, B, Zone::Battlefield, "Forest");
            t.phase(B, Step::Main1);
            t.cast(x);
            assert!(t.g.obj(y).tapped && t.g.obj(t.field(B, "Island")).tapped);
            assert!(!t.g.obj(z).tapped);
        }
        "Flummoxed Cyclops" => {
            let mut single = t.clone();
            single.oppose(&[drake]);
            single.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            single.run(Action::DeclareBlockers {
                blocks: vec![(c, drake)],
            });
            t.oppose(&[enemy, drake]);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            assert!(t
                .g
                .clone()
                .submit(
                    A,
                    Action::DeclareBlockers {
                        blocks: vec![(c, drake)]
                    }
                )
                .is_err());
            assert!(t
                .g
                .clone()
                .submit(
                    A,
                    Action::DeclareBlockers {
                        blocks: vec![(c, enemy)]
                    }
                )
                .is_err());
        }
        "MACH-1, Swooping Scoundrel" => {
            let x = hand!("Revitalize");
            t.cast(c);
            t.sight(true, 1);
            t.cast(x);
            t.life(43, 40);
            t.sight(true, 1);
        }
        "Essence Symbiote" => {
            let mut fixture=mtg_engine::CardDb::from_texts(["Name:Test Mutating Beast\nManaCost:3 G\nTypes:Creature Beast\nPT:3/4\nK:Mutate:1 G"]);
            let fixture = fixture.get("Test Mutating Beast").unwrap();
            let x = t.g.create_card(A, fixture, Zone::Hand);
            t.g.refresh();
            let a=t.legal(x,|a|matches!(a,Action::Cast{choices,..} if choices.alt.is_some()&&choices.targets.iter().flatten().any(|id|*id==Target::Object(bear))));
            t.run(a);
            t.life(42, 40);
            assert_eq!(t.g.obj(bear).counters.values().sum::<i32>(), 1);
        }
        "Fight the _____ Fight" => {
            let mut fixture=mtg_engine::CardDb::from_texts(["Name:Test Sticker Sheet\nManaCost:no cost\nTypes:Stickers\nK:StickerSheet:W1\nSVar:W1:Kind$ Name | Word$ Mountain"]);
            let fixture = fixture.get("Test Sticker Sheet").unwrap();
            t.g.set_sticker_sheets(A, vec![fixture]);
            t.aim = Target::Object(enemy);
            t.submit(Action::cast(c, vec![Target::Object(bear)]));
            t.until(|g| {
                matches!(
                    g.pending(),
                    Decision::PickOptions {
                        purpose: Purpose::ChooseSticker,
                        ..
                    }
                )
            });
            t.run(Action::PickOptions { picks: vec![0] });
            let id = t.field(A, n);
            assert_eq!(t.g.stickers_on(id).len(), 1);
            t.check_pt(bear, 2, 4);
            t.dead(B, "Memnite");
        }
        "Purity" => {
            let x = hand!("Murder");
            let y = hand!("Shock");
            t.spell(y, Target::Player(A));
            t.life(42, 40);
            t.spell(x, Target::Object(c));
            assert_eq!(t.count(&t.g.player(A).library, n), 1);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::Shuffled { player: A })));
        }
        "Seraph" => {
            let x = hand!("Murder");
            let steal = add(&mut t, B, Zone::Hand, "Control Magic");
            for _ in 0..4 {
                add(&mut t, B, Zone::Battlefield, "Island");
            }
            let wall = add(&mut t, B, Zone::Battlefield, "Wall of Air");
            let mut stale = t.clone();
            stale.attack(c);
            stale.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            stale.run(Action::DeclareBlockers {
                blocks: vec![(wall, c)],
            });
            stale.next();
            stale.spell(x, Target::Object(wall));
            stale.phase(A, Step::End);
            stale.dead(B, "Wall of Air");
            t.attack(c);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            t.run(Action::DeclareBlockers {
                blocks: vec![(drake, c)],
            });
            t.phase(A, Step::End);
            let id = t.field(A, "Wind Drake");
            let mut theft = t.clone();
            theft.phase(B, Step::Main1);
            theft.spell(steal, Target::Object(c));
            assert_eq!(theft.g.obj(c).controller, B);
            assert!(!theft.g.battlefield.contains(&id));
            theft.dead(B, "Wind Drake");
            assert!(theft
                .events
                .iter()
                .any(|ev| matches!(ev,Event::Sacrificed{card,player:A} if *card==id)));
            t.spell(x, Target::Object(c));
            assert!(!t.g.battlefield.contains(&id));
            t.dead(B, "Wind Drake");
            assert!(t
                .events
                .iter()
                .any(|ev| matches!(ev,Event::Sacrificed{card,player:A} if *card==id)));
        }
        _ => panic!("unverified trigger {n}"),
    }
}

// Exercise the actual crew ability rather than assuming that the first
// activation on a Vehicle is crew. No spare mana, and only 1/1 pilots.
pub(super) fn check_crew(db: &mut mtg_engine::CardDb, n: &str, need: usize) {
    let mut field = vec!["Memnite"; need];
    field.extend([n, "Glorious Anthem"]);
    // Hearse needs a boost. The Last Ride scales inversely with our life.
    if n != "Unlicensed Hearse" { field.pop(); }
    let life = if n == "The Last Ride" { 9 } else { 20 };
    let g = scenario::build(db, &serde_json::from_value(json!({
        "name": n, "players": [
            {"battlefield":field,"life":life,"library":["Island","Forest"]},
            {"battlefield":["Runeclaw Bear"],"library":["Island","Forest"]}
        ], "start":{"turn":4,"active":0,"phase":"main1"}
    })).unwrap()).unwrap();
    let mut t = Trial { g, events:vec![], aim:Target::Player(B), prefer:"", max_targets:false };
    let id = t.field(A,n);
    assert_eq!(t.g.crew_need(id),Some(need as u32));
    assert!(!t.g.is_creature(id));
    let pilots:Vec<_> = t.g.battlefield.iter().copied()
        .filter(|&x| t.g.obj(x).card.name=="Memnite").collect();
    let mut action=t.legal(id,|a|matches!(a,Action::Activate{choices,..} if !choices.tap.is_empty()));
    let Action::Activate{ref mut choices,..}=action else {unreachable!()};
    choices.tap=pilots.clone();
    let mut short=action.clone();
    if let Action::Activate{choices,..}=&mut short {
        choices.tap.truncate(if field.len()==need+1 {need-1}else{0});
    }
    assert!(t.g.check_action(A,&short).is_err());
    t.submit(action);
    assert!(pilots.iter().all(|&x| t.g.obj(x).tapped));
    assert!(!t.g.is_creature(id));
    t.until(ready);
    assert!(t.g.is_creature(id));
    if n == "The Last Ride" { t.check_pt(id, 4, 4); }
    t.phase(B,Step::Main1);
    assert!(t.g.battlefield.contains(&id) && !t.g.is_creature(id));
}
