//! Face choice, chapter changes, siege defeat and planeswalker regressions.
use super::*;
use mtg_engine::{
    card::{CardType, CounterKind, Keyword},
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
fn x(x: u32) -> Choices {
    Choices {
        x,
        ..Choices::default()
    }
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
    allow_free_cast: bool,
}
impl Table {
    fn new(g: Game) -> Self {
        Self {
            g,
            aim: P(B),
            prefer: "",
            scry: 0,
            allow_free_cast: false,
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
                Decision::PickTargets { options, .. } if options.contains(&self.aim) => {
                    Action::PickTargets {
                        targets: vec![self.aim],
                    }
                }
                Decision::PickOptions {
                    purpose: Purpose::TriggerMode,
                    max: 2,
                    ..
                } => Action::PickOptions { picks: vec![1] },
                Decision::PickOptions { options, .. } if options == [Opt::Yes, Opt::No] => {
                    Action::yes(true)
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
                        Purpose::CastCard if self.allow_free_cast => max,
                        Purpose::ChooseCard
                        | Purpose::Discard
                        | Purpose::CopyChoice
                        | Purpose::Search
                        | Purpose::Surveil
                        | Purpose::Dig => max,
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

const FACES: &[(&str, &str)] = &[
    ("Alrund, God of the Cosmos", "Hakka, Whispering Raven"),
    ("Arlinn Kord", "Arlinn, Embraced by the Moon"),
    ("Arlinn, the Pack's Hope", "Arlinn, the Moon's Fury"),
    ("Augmenter Pugilist", "Echoing Equation"),
    ("Azusa's Many Journeys", "Likeness of the Seeker"),
    ("Befriending the Moths", "Imperial Moth"),
    ("Behold the Unspeakable", "Vision of the Unspeakable"),
    ("Birgi, God of Storytelling", "Harnfel, Horn of Bounty"),
    ("Blex, Vexing Pest", "Search for Blex"),
    ("Boseiju Reaches Skyward", "Branch of Boseiju"),
    ("Bruce Banner", "The Incredible Hulk"),
    ("Cosima, God of the Voyage", "The Omenkeel"),
    ("Eddie Brock", "Venom, Lethal Protector"),
    ("Egon, God of Death", "Throne of Death"),
    ("Era of Enlightenment", "Hand of Enlightenment"),
    ("Esika, God of the Tree", "The Prismatic Bridge"),
    ("Extus, Oriq Overlord", "Awaken the Blood Avatar"),
    ("Fable of the Mirror-Breaker", "Reflection of Kiki-Jiki"),
    ("Flamescroll Celebrant", "Revel in Silence"),
    ("Garruk Relentless", "Garruk, the Veil-Cursed"),
    ("Gwen Stacy", "Ghost-Spider"),
    ("Halvar, God of Battle", "Sword of the Realms"),
    ("Hidetsugu Consumes All", "Vessel of the All-Consuming"),
    ("Invasion of Alara", "Awaken the Maelstrom"),
    ("Invasion of Amonkhet", "Lazotep Convert"),
    ("Invasion of Arcavios", "Invocation of the Founders"),
    ("Invasion of Azgol", "Ashen Reaper"),
    ("Invasion of Belenon", "Belenon War Anthem"),
    ("Invasion of Dominaria", "Serra Faithkeeper"),
    ("Invasion of Eldraine", "Prickle Faeries"),
    ("Invasion of Ergamon", "Truga Cliffcharger"),
    ("Invasion of Fiora", "Marchesa, Resolute Monarch"),
    ("Invasion of Gobakhan", "Lightshield Array"),
    ("Invasion of Ikoria", "Zilortha, Apex of Ikoria"),
    ("Invasion of Innistrad", "Deluge of the Dead"),
    ("Invasion of Ixalan", "Belligerent Regisaur"),
    ("Invasion of Kaladesh", "Aetherwing, Golden-Scale Flagship"),
    ("Invasion of Kaldheim", "Pyre of the World Tree"),
    ("Invasion of Kamigawa", "Rooftop Saboteurs"),
    ("Invasion of Karsus", "Refraction Elemental"),
    ("Invasion of Kylem", "Valor's Reach Tag Team"),
    ("Invasion of Lorwyn", "Winnowing Forces"),
    ("Invasion of Mercadia", "Kyren Flamewright"),
    ("Invasion of Moag", "Bloomwielder Dryads"),
    ("Invasion of Muraganda", "Primordial Plasm"),
    ("Invasion of New Capenna", "Holy Frazzle-Cannon"),
    ("Invasion of New Phyrexia", "Teferi Akosa of Zhalfir"),
    ("Invasion of Pyrulea", "Gargantuan Slabhorn"),
    ("Invasion of Ravnica", "Guildpact Paragon"),
    ("Invasion of Regatha", "Disciples of the Inferno"),
    ("Invasion of Segovia", "Caetus, Sea Tyrant of Segovia"),
    ("Invasion of Shandalar", "Leyline Surge"),
    ("Invasion of Tarkir", "Defiant Thundermaw"),
    ("Invasion of Theros", "Ephara, Ever-Sheltering"),
    ("Invasion of Tolvada", "The Broken Sky"),
    ("Invasion of Ulgrotha", "Grandmother Ravi Sengir"),
    ("Invasion of Vryn", "Overloaded Mage-Ring"),
    ("Invasion of Xerex", "Vertex Paladin"),
    ("Invasion of Zendikar", "Awakened Skyclave"),
    ("Inventive Iteration", "Living Breakthrough"),
    ("Jadzi, Oracle of Arcavios", "Journey to the Oracle"),
    ("Jennifer Walters", "The Sensational She-Hulk"),
    ("Jorn, God of Winter", "Kaldring, the Rimestaff"),
    ("Jugan Defends the Temple", "Remnant of the Rising Star"),
    ("Kianne, Dean of Substance", "Imbraham, Dean of Theory"),
    ("King T'Challa", "Black Panther, Hope Enduring"),
    ("Kolvori, God of Kinship", "The Ringhart Crest"),
    ("Kumano Faces Kakkazan", "Etching of Kumano"),
    ("Life of Toshiro Umezawa", "Memory of Toshiro"),
    ("Magik, Illyana Rasputin", "Darkchild, Demon Uncaged"),
    ("Michiko's Reign of Truth", "Portrait of Michiko"),
    ("Mila, Crafty Companion", "Lukka, Wayward Bonder"),
    ("Miles Morales", "Ultimate Spider-Man"),
    ("Monica Rambeau", "Photon, Living Light"),
    ("Norman Osborn", "Green Goblin"),
    ("Okiba Reckoner Raid", "Nezumi Road Captain"),
    ("Oko, Lorwyn Liege", "Oko, Shadowmoor Scion"),
    ("Pestilent Cauldron", "Restorative Burst"),
    ("Peter Parker", "Amazing Spider-Man"),
    ("Plargg, Dean of Chaos", "Augusta, Dean of Order"),
    ("Reidane, God of the Worthy", "Valkmira, Protector's Shield"),
    ("Rowan, Scholar of Sparks", "Will, Scholar of Frost"),
    ("Selfless Glyphweaver", "Deadly Vanity"),
    ("Shaile, Dean of Radiance", "Embrose, Dean of Shadow"),
    ("Tales of Master Seshiro", "Seshiro's Living Legacy"),
    ("Teachings of the Kirin", "Kirin-Touched Orochi"),
    ("Tergrid, God of Fright", "Tergrid's Lantern"),
    ("The Dragon-Kami Reborn", "Dragon-Kami's Egg"),
    ("The Fall of Lord Konda", "Fragment of Konda"),
    ("The Kami War", "O-Kagachi Made Manifest"),
    ("The Legend of Kuruk", "Avatar Kuruk"),
    ("The Legend of Kyoshi", "Avatar Kyoshi"),
    ("The Legend of Roku", "Avatar Roku"),
    ("The Legend of Yangchen", "Avatar Yangchen"),
    ("The Long Reach of Night", "Animus of Night's Reach"),
    ("The Modern Age", "Vector Glider"),
    ("The Restoration of Eiganjo", "Architect of Restoration"),
    ("The Rise of Sozin", "Fire Lord Sozin"),
    ("The Shattered States Era", "Nameless Conqueror"),
    ("Tony Stark", "The Invincible Iron Man"),
    ("Toralf, God of Fury", "Toralf's Hammer"),
    ("Torrent Sculptor", "Flamethrower Sonata"),
    ("Tribute to Horobi", "Echo of Death's Wail"),
    ("Uvilda, Dean of Perfection", "Nassari, Dean of Expression"),
    ("Valentin, Dean of the Vein", "Lisette, Dean of the Root"),
    ("Valki, God of Lies", "Tibalt, Cosmic Impostor"),
    ("Wandering Archaic", "Explore the Vastlands"),
    ("Welcome to . . .", "Jurassic Park"),
];

const BOLT: &str = "Lightning Bolt";
const BLANK: fn() -> Choices = Choices::default;
impl Table {
    fn count(&self, id: ObjectId, key: &str) -> i32 {
        self.g
            .obj(id)
            .counters
            .get(&CounterKind::Named(key.into()))
            .copied()
            .unwrap_or(0)
    }
    fn ex(&self, p: PlayerId) -> usize {
        self.g.player(p).exile.len()
    }
    fn act(&mut self, src: ObjectId, index: usize, ch: Choices) {
        self.run(Action::Activate {
            source: src,
            index,
            choices: ch,
        })
    }
    fn auto(&mut self, src: ObjectId, index: usize) {
        let a = self
            .legal(src)
            .into_iter()
            .find(|a| matches!(a,Action::Activate{index:k,..} if *k==index))
            .unwrap_or_else(|| panic!("No activation {index} on {}", self.name(src)));
        self.run(a)
    }
    fn mana(&mut self, src: ObjectId) {
        let a = self.g.legal_mana_actions(A, &|id| id == src);
        self.run(a[0].clone());
    }
    fn tok(&self, sub: &str, n: usize, pt: (i32, i32)) -> ObjectId {
        let v = self.token(A, sub);
        assert_eq!(v.len(), n, "{sub}");
        for &id in &v {
            assert_eq!(self.stats(id), pt, "{sub}");
        }
        v[0]
    }
}

pub(super) fn check(g: Game, row: &Value, db: &mut CardDb) {
    let original = Table::new(g);
    let id = original.g.player(A).hand[0];
    let i = row["dawn"].as_u64().unwrap() as usize;
    let (front, back) = FACES[i];
    if matches!(i, 2 | 20 | 71 | 81) {
        hand_support(i, row, db);
    }
    assert_eq!(original.name(id), front);
    assert_eq!(row["name"], front);
    assert_eq!(original.g.obj(id).card.faces[0].name, back);
    if i == 77 {
        cauldron_paths(row, db);
    }
    if matches!(i, 34 | 65) {
        let mut flash = original.clone();
        flash.phase(B, Step::Main1);
        flash.me();
        assert!(flash
            .legal(id)
            .iter()
            .any(|a| matches!(a,Action::Cast{choices,..} if choices.face.is_none())));
    }
    if i == 6 {
        let mut spec = row["fixture"].clone();
        spec["players"][0]["hand"]
            .as_array_mut()
            .unwrap()
            .push(Value::from("Island"));
        let mut extra = Table::new(
            mtg_engine::scenario::build(db, &serde_json::from_value(spec).unwrap()).unwrap(),
        );
        extra.cast(front, BLANK());
        extra.next();
        assert_eq!(extra.scry, 2);
        assert_eq!((extra.hand(A), extra.deck(A)), (4, 13));
    }
    let actions = original.legal(id);
    let modal = matches!(i,0|3|7|8|10..=13|15|16|18|20|21|60..=62|64..=66|69|71..=74|77..=83|86|99..=101|103..=106);
    assert_eq!(
        actions
            .iter()
            .any(|a| matches!(a,Action::Cast{choices,..}if choices.face==Some(0))),
        modal
    );
    for reverse in [false, true] {
        if reverse && !modal {
            break;
        }
        let mut t = original.clone();
        t.aim = match i {
            5 | 40 | 43 | 63 | 68 | 70 | 72 | 84 | 85 => O(t.own(BEAR)),
            34 | 38 | 41 | 48 | 57 | 59 | 88 | 89 | 98 => O(t.foe(BALOTH)),
            44 => O(t.foe(BEAR)),
            9 => O(t.find(A, "Swamp", Graveyard)),
            51 | 54 => O(t.find(A, DRAKE, Graveyard)),
            107 => O(t.foe("Bonesplitter")),
            _ => P(B),
        };
        t.prefer = match i {
            24 => DRAKE,
            30 | 42 | 56 => "Island",
            45 => ROCK,
            71 => BEAR,
            101 => "Divination",
            _ => "",
        };
        let mut c = actions
            .iter()
            .find_map(|a| match a {
                Action::Cast { choices, .. } if choices.face.is_some() == reverse => {
                    Some(choices.clone())
                }
                _ => None,
            })
            .expect("missing cast choice");
        if matches!(i, 33 | 46) {
            c.x = 2;
        }
        if i == 3 && reverse {
            c.targets = vec![vec![O(t.own(BEAR))]]
        }
        if i == 77 && reverse {
            c.targets = vec![vec![
                O(t.find(A, DRAKE, Graveyard)),
                O(t.find(A, ROCK, Graveyard)),
            ]]
        }
        let spell = t.put_on_stack(id, c);
        assert_eq!(t.name(spell), if reverse { back } else { front });
        t.settle();

        let src = t.g.obj(spell).moved_to.expect("spell left stack");
        if reverse {
            let dest = match i {
                18 | 77 => Exile,
                3 | 8 | 16 | 82 | 101 | 106 => Graveyard,
                60 => Hand,
                _ => Battlefield,
            };
            assert_eq!(t.g.obj(src).zone, dest);
            assert_eq!(t.name(src), if dest == Battlefield { back } else { front });
            extra_face(t.clone(), i, src, true);
            modal_back(&original, &mut t, i, src);
        } else {
            assert_eq!(t.g.obj(src).zone, Battlefield);
            assert_eq!(t.name(src), front);
            extra_face(t.clone(), i, src, false);
            if modal {
                modal_front(&original, &mut t, i, src)
            } else if (23..=58).contains(&i) {
                battle(&original, &mut t, i, src)
            } else if matches!(i, 1 | 2 | 19 | 76) {
                walker(&mut t, i, src)
            } else {
                saga(&original, &mut t, i, src)
            }
        }
    }
}

fn battle(b: &Table, t: &mut Table, i: usize, s: ObjectId) {
    let d = [
        7, 4, 7, 4, 5, 5, 4, 5, 4, 3, 6, 5, 4, 4, 4, 4, 4, 5, 5, 4, 5, 6, 4, 6, 4, 4, 5, 4, 4, 5,
        4, 5, 5, 4, 4, 3,
    ][i - 23];
    assert_eq!(t.g.obj(s).form.protector, Some(B));
    assert_eq!(t.count(s, "DEFENSE"), d);
    let ids = practice::Printings::default();
    siege_entry(b, t, i);
    let mut left = d;
    while left > 0 {
        assert_eq!(t.g.obj(s).zone, Battlefield);
        assert_eq!(t.count(s, "DEFENSE"), left);
        for viewer in [A, B] {
            let face = crate::wire::card(&t.g, &ids, &t.g.card_view_for(s, viewer), "Battlefield");
            assert_eq!(face["battle"], true);
            assert_eq!(face["protectingPlayerSeat"], B.0 + 1);
            assert_eq!(face["defense"], left);
        }
        assert!(t.g.cast_window().is_none());
        let bolt = t.find(A, BOLT, if i == 37 { Exile } else { Hand });
        let mut c = if i == 37 {
            t.legal(bolt)
                .into_iter()
                .find_map(|a| {
                    if let Action::Cast { choices, .. } = a {
                        Some(choices)
                    } else {
                        None
                    }
                })
                .expect("permission to cast from exile")
        } else {
            BLANK()
        };
        c.targets = vec![vec![O(s)]];
        t.put_on_stack(bolt, c);
        left -= 3;
        if left > 0 {
            t.settle()
        } else {
            t.until(|g| g.cast_window().is_some() || quiet(g));
        }
    }
    let ex = moved(&t.g, s, Exile);
    let w = t.g.cast_window().expect("no aftermath");
    assert_eq!((w.card, w.face, w.player), (ex, Some(0), A));
    let offer = practice::menu(&t.g, &Selection::default(), false).expect("offer defeated siege");
    assert_eq!(offer.kind, "InputConfirm", "{}", offer.message);
    let preview = crate::wire::siege_preview(&t.g, &ids, ex, A);
    assert_eq!(preview["name"], FACES[i].1);
    assert_eq!(preview["backFace"], true);
    assert_ne!(preview["battle"], true);
    assert!(preview.get("defense").is_none());
    let bot = practice::bot(&t.g, A);
    assert!(matches!(&bot, Action::Cast { card, choices } if *card == ex && choices.face == Some(0)));
    assert!(t.g.check_action(A, &bot).is_ok());
    let decline_action = offer.choices.iter().find(|c| c.key == "no").unwrap();
    assert!(matches!(&decline_action.answer, Answer::Submit(Action::Pass)));
    let mut decline = t.clone();
    decline.run(Action::Pass);
    assert_eq!(decline.g.obj(ex).zone, Exile);
    let mut ch = Choices {
        face: Some(0),
        alt: Some(mtg_engine::decision::AltCast::Free),
        ..BLANK()
    };
    if i == 23 {
        ch.targets = vec![vec![P(A)], vec![O(t.foe(BALOTH))]];
    }
    let yes = offer.choices.into_iter().find(|c| c.key == "yes").unwrap();
    let action = match yes.answer {
        Answer::Submit(a) if i != 23 => a,
        Answer::AimAmount(a) if i == 23 => {
            let mut sel = Selection { variable: Some(a), aiming: Some((ex, false)), ..Selection::default() };
            let mut final_action = None;
            for &target in ch.targets.iter().flatten() {
                let choices = practice::menu(&t.g, &sel, false).expect("Awaken the Maelstrom targets");
                assert_eq!(choices.kind, "InputSelectTargets");
                let key = match target {
                    P(p) => format!("player:{}", p.0 + 1),
                    O(id) => format!("card:{}", id.0 + 1),
                };
                match choices.choices.into_iter().find(|v| v.key == key).expect("legal target").answer {
                    Answer::PickNewTarget(id) => sel.new_targets.push(id),
                    Answer::Submit(a) => final_action = Some(a),
                    _ => panic!("unexpected siege target response"),
                }
            }
            final_action.expect("missing final target")
        }
        _ => panic!("unexpected siege choice {}", FACES[i].1),
    };
    assert!(matches!(&action, Action::Cast { card, choices } if *card == ex
        && choices.face == ch.face && choices.alt == ch.alt && choices.targets == ch.targets));
    let before = t.tapped();
    t.play(action);
    let card = moved(&t.g, ex, Stack);
    assert_eq!(t.name(card), FACES[i].1);
    let spell = crate::wire::card(&t.g, &ids, &t.g.card_view(card), "Stack");
    assert_ne!(spell["battle"], true);
    assert!(spell.get("protectingPlayerSeat").is_none());
    assert!(spell.get("defense").is_none());
    assert_eq!(before, t.tapped());
    t.settle();
    let dest = if matches!(i, 23 | 40) {
        Graveyard
    } else {
        Battlefield
    };
    let back = moved(&t.g, card, dest);
    assert_eq!(
        t.name(back),
        if i == 24 {
            DRAKE
        } else if dest == Battlefield {
            FACES[i].1
        } else {
            FACES[i].0
        }
    );
    if matches!(i,24|26|28..=31|33|35|38|39|41..=44|47..=50|52|53|55|57|58) {
        back_combat(t.clone(), i, back);
    }
    siege_back(t, i, back)
}

fn siege_entry(b: &Table, t: &Table, i: usize) {
    use Keyword::*;
    let foe = || b.foe(BALOTH);
    let bear = || b.own(BEAR);
    match i {
        23 => {
            assert_eq!(t.deck(A), 15);
            assert_eq!(t.ex(A), 0);
            t.card(BEAR);
        }
        24 => {
            assert_eq!(
                (t.deck(A), t.deck(B), t.hand(B), t.grave(A), t.grave(B)),
                (12, 13, 1, 3, 4)
            );
            t.card("Plains");
        }
        25 => {
            t.card(SHOCK);
            assert_eq!(t.deck(A), 15);
        }
        26 => {
            moved(&t.g, foe(), Graveyard);
            assert_eq!(t.life().1, 19);
        }
        27 | 46 => {
            let id = t.tok("Knight", if i == 27 { 1 } else { 2 }, (2, 2));
            assert!(t.kw(id, Vigilance));
        }
        28 => assert_eq!((t.life().0, t.deck(A), t.hand(A)), (24, 15, 4)),
        29 => assert_eq!((t.hand(B), t.grave(B)), (0, 2)),
        30 => {
            assert_eq!(t.token(A, "Treasure").len(), 1);
            assert_eq!((t.deck(A), t.grave(A)), (15, 1));
        }
        31 => {
            moved(&t.g, bear(), Graveyard);
            moved(&t.g, foe(), Graveyard);
        }
        32 => {
            moved(&t.g, b.find(B, BEAR, Hand), Exile);
            assert_eq!(t.hand(B), 1);
        }
        33 => {
            t.own(ROCK);
            assert_eq!(t.deck(A), 15);
        }
        34 | 41 => {
            moved(&t.g, foe(), Graveyard);
        }
        35 | 47 => {
            if i == 47 {
                assert_eq!(t.scry, 3);
            }
            t.card("Forest");
            assert_eq!(t.deck(A), 15);
        }
        36 => {
            let id = t.tok("Thopter", 1, (1, 1));
            assert!(t.kw(id, Flying));
        }
        37 => {
            assert_eq!((t.ex(A), t.hand(A), t.deck(A)), (3, 3, 13));
            t.card("Forest");
        }
        38 => {
            assert!(t.g.obj(foe()).tapped);
            assert_eq!(t.count(foe(), "STUN"), 1);
        }
        39 => {
            moved(&t.g, bear(), Graveyard);
            moved(&t.g, b.foe(BEAR), Graveyard);
        }
        40 => {
            assert_eq!(t.stats(bear()), (4, 2));
            assert!(t.kw(bear(), Vigilance) && t.kw(bear(), Haste));
        }
        42 => {
            assert_eq!((t.deck(A), t.grave(A), t.hand(A)), (14, 1, 6));
        }
        43 => {
            assert_eq!(t.plus(bear()), 1);
            assert_eq!(t.plus(foe()), 0);
        }
        44 => {
            assert_eq!(t.plus(bear()), 1);
            moved(&t.g, b.foe(BEAR), Graveyard);
            assert_eq!(t.g.obj(bear()).damage, 2);
        }
        45 => {
            moved(&t.g, b.own(ROCK), Graveyard);
            moved(&t.g, foe(), Exile);
        }
        48 => {
            moved(&t.g, foe(), Exile);
        }
        49 => assert_eq!(t.life().1, 16),
        50 => {
            let id = t.tok("Kraken", 2, (1, 1));
            assert!(t.kw(id, Trample));
        }
        51 | 54 => {
            moved(
                &t.g,
                b.find(A, DRAKE, Graveyard),
                if i == 51 { Hand } else { Battlefield },
            );
        }
        52 => assert_eq!(t.life().1, 18),
        53 => {
            t.card("Pacifism");
            assert_eq!(t.deck(A), 15);
        }
        55 => assert_eq!(t.life(), (23, 17)),
        56 => assert_eq!((t.deck(A), t.hand(A), t.grave(A)), (13, 6, 1)),
        57 => {
            moved(&t.g, foe(), Hand);
        }
        58 => {
            assert_eq!(t.deck(A), 14);
            assert_eq!(
                t.g.permanents_of(A)
                    .iter()
                    .filter(|&&k| !b.g.battlefield.contains(&k)
                        && t.g.obj(k).tapped
                        && t.g.characteristics(k).is(CardType::Land))
                    .count(),
                2
            );
        }
        _ => unreachable!(),
    }
}
fn siege_back(t: &mut Table, i: usize, s: ObjectId) {
    use Keyword::*;
    if matches!(i, 26 | 31) {
        assert!(t.kw(s, Menace));
    }
    match i {
        23 => {
            assert_eq!(t.plus(t.own(BEAR)), 3);
            assert_eq!(t.grave(B), 1);
            assert_eq!(t.deck(A), 13);
            assert_eq!(t.board(A, BEAR).len(), 2);
        }
        24 => {
            assert_eq!(t.stats(s), (4, 4));
            assert!(t.kw(s, Flying));
            assert!(t.g.characteristics(s).types.has_subtype("Zombie"));
        }
        25 => {
            t.cast(SHOCK, one(P(B)));
            assert_eq!(t.life().1, 16);
        }
        26 => {
            t.phase(A, Step::End);
            assert_eq!(t.plus(s), 1);
            assert!(t.kw(s, Menace));
        }
        27 => {
            t.tok("Knight", 1, (3, 3));
            assert_eq!(t.stats(t.own(BEAR)), (3, 3));
        }
        28 => {
            assert!(t.kw(s, Flying) && t.kw(s, Vigilance));
            t.next();
            t.attack(&[s]);
            assert!(!t.g.obj(s).tapped);
            t.post();
            assert_eq!(t.life().1, 16);
        }
        29 => {
            t.phase(B, Step::Upkeep);
            assert_eq!(t.life().1, 18);
        }
        30 => {
            assert!(t.kw(s, Trample));
            assert_eq!((t.grave(A), t.deck(A)), (4, 14));
        }
        31 => {
            t.next();
            assert_eq!((t.hand(A), t.life().0), (3, 19));
        }
        32 => {
            t.activate(s, BLANK());
            assert!(t.kw(t.own(BEAR), Indestructible) && t.kw(t.own(BEAR), Hexproof));
        }
        33 => {
            assert_eq!(t.stats(s), (8, 8));
            assert!(t.kw(s, Reach));
            t.next();
            t.attack(&[s]);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            let blocker = t.foe(BALOTH);
            t.run(Action::DeclareBlockers {
                blocks: vec![(blocker, s)],
            });
            t.post();
            assert_eq!(t.life().1, 12);
            assert_eq!(t.g.obj(blocker).damage, 0);
        }
        34 => {
            t.tok("Zombie", 2, (2, 2));
            let id = t.find(B, BALOTH, Graveyard);
            t.activate(s, one(O(id)));
            moved(&t.g, id, Exile);
            t.tok("Zombie", 3, (2, 2));
        }
        35 => {
            assert!(!t.kw(s, Indestructible));
            t.cast(ROCK, BLANK());
            assert!(t.kw(s, Indestructible));
        }
        36 => {
            t.auto(s, 0);
            assert_eq!(t.stats(s), (2, 4));
            assert!(t.kw(s, Flying) && t.g.characteristics(s).is(CardType::Creature));
        }
        37 => {
            let old = t.ex(A);
            t.activate(
                s,
                Choices {
                    discard: vec![t.card("Forest")],
                    ..one(P(B))
                },
            );
            assert_eq!((t.life().1, t.ex(A)), (18, old + 1));
        }
        38 => {
            t.next();
            let n = t.deck(A);
            t.attack(&[s]);
            t.post();
            assert_eq!(t.deck(A), n - 1);
            assert_eq!(t.life().1, 18);
        }
        39 => {
            t.cast(ROCK, BLANK());
            assert_eq!(t.life().1, 18);
        }
        40 => {
            t.tok("Warrior", 2, (3, 2));
            t.next();
            let ids = t.token(A, "Warrior");
            t.attack(&ids);
            t.tok("Warrior", 2, (4, 3));
        }
        41 => assert_eq!(t.stats(s), (19, 19)),
        42 => {
            t.next();
            t.auto(s, 0);
            let id = t.tok("Elemental", 2, (2, 1));
            assert!(t.kw(id, Haste));
        }
        43 => {
            t.phase(A, Step::End);
            assert_eq!(t.plus(t.own(BEAR)), 2);
        }
        44 => {
            t.aim = O(t.own(BEAR));
            t.attack(&[t.own(BEAR)]);
            assert_eq!(t.stats(t.own(BEAR)), (5, 5));
        }
        45 => {
            let bear = t.own(BEAR);
            t.activate(s, one(O(bear)));
            t.attack(&[bear]);
            assert_eq!(t.plus(bear), 1);
        }
        46 => {
            teferi_paths(t.clone(), s);
            assert_eq!(t.count(s, "LOYALTY"), 4);
            t.auto(s, 1);
            assert_eq!(t.count(s, "LOYALTY"), 2);
            t.tok("Knight", 2, (3, 2));
        }
        47 => {
            assert!(t.kw(s, Trample));
            assert_eq!(t.stats(s), (4, 4));
        }
        48 => {
            t.cast("Watchwolf", BLANK());
            t.card("Watchwolf");
            assert_eq!(t.deck(A), 15);
        }
        49 => {
            t.cast(BOLT, one(P(B)));
            assert_eq!(t.life().1, 11);
            assert_eq!(t.stats(s), (5, 5));
        }
        50 => {
            let bear = t.own(BEAR);
            t.attack(&[bear]);
            assert!(t.g.obj(bear).tapped);
            t.aim = O(bear);
            t.phase(A, Step::End);
            assert!(!t.g.obj(bear).tapped);
        }
        51 => {
            t.prefer = DRAKE;
            t.next();
            t.own(DRAKE);
        }
        52 => {
            t.next();
            t.attack(&[s]);
            assert_eq!(t.life().1, 16);
            assert!(t.kw(s, Flying) && t.kw(s, Trample));
        }
        53 => {
            t.cast("Pacifism", one(O(t.foe(BALOTH))));
            assert_eq!(t.deck(A), 14);
        }
        54 => {
            t.phase(A, Step::End);
            let id = t.tok("Spirit", 1, (2, 1));
            assert!(t.kw(id, Lifelink) && t.kw(id, Flying));
        }
        55 => {
            t.cast(BOLT, one(O(t.foe(BEAR))));
            assert_eq!(t.plus(s), 1);
            assert_eq!(t.life().0, 24);
        }
        56 => {
            t.put_on_stack(t.card(BOLT), one(P(B)));
            t.auto(s, 0);
            assert_eq!(t.life().1, 14);
            moved(&t.g, s, Graveyard);
        }
        57 => {
            assert_eq!(t.stats(s), (2, 2));
            assert!(t.kw(s, Flying));
            t.cast(BOLT, one(O(t.own(BEAR))));
            assert_eq!(t.stats(s), (1, 1));
        }
        58 => {
            assert!(t.g.characteristics(s).is(CardType::Land));
            assert!(t.kw(s, Vigilance) && t.kw(s, Haste));
            let old = t.g.player(A).pool.total();
            t.mana(s);
            assert_eq!(t.g.player(A).pool.total(), old + 1);
        }
        _ => unreachable!(),
    }
}

fn saga(b: &Table, t: &mut Table, i: usize, s: ObjectId) {
    use Keyword::*;
    let bear = || b.own(BEAR);
    let foe = || b.foe(BALOTH);
    for chapter in 1..=2 {
        if chapter == 2 {
            t.next();
        }
        assert_eq!(t.name(s), FACES[i].0);
        assert_eq!(t.g.obj(s).zone, Battlefield);
        assert_eq!(t.count(s, "LORE"), chapter);
        assert!(t.board(A, FACES[i].1).is_empty());
        match (i, chapter) {
            (4, 1) => {
                for n in ["Island", "Forest"] {
                    t.run(Action::PlayLand {
                        card: t.card(n),
                        back: false,
                    })
                }
                assert_eq!(t.hand(A), 0);
            }
            (4, 2) => assert_eq!(t.life().0, 23),
            (5, _) => {
                assert_eq!(t.stats(bear()), (3, 3));
                assert!(t.kw(bear(), Flying));
            }
            (6, 1) => assert_eq!(t.stats(foe()), (2, 4)),
            (6, 2) => {
                assert_eq!((t.hand(A), t.deck(A), t.scry), (5, 11, 0));
                assert_eq!(t.stats(foe()), (4, 4));
            }
            (9, 1) => {
                assert_eq!(t.hand(A), 2);
                assert!(t.g.player(A).hand.iter().all(|&c| t.name(c) == "Forest"));
            }
            (9, 2) => {
                let swamp = moved(&t.g, b.find(A, "Swamp", Graveyard), Library);
                assert_eq!(t.g.player(A).library.last(), Some(&swamp));
            }
            (14, 1) => assert_eq!(t.scry, 2),
            (14, 2) => assert_eq!(t.life().0, 22),
            (17, 1) => {
                t.tok("Goblin", 1, (2, 2));
            }
            (17, 2) => {
                assert_eq!((t.grave(A), t.deck(A)), (1, 14));
                t.card("Island");
            }
            (22, 1) => {
                moved(&t.g, b.own(ROCK), Graveyard);
            }
            (22, 2) => {
                assert_eq!(t.grave(A), 0);
                t.find(A, ROCK, Exile);
            }
            (59, 1) => {
                moved(&t.g, foe(), Hand);
            }
            (59, 2) => assert_eq!(t.hand(A), 2),
            (63, 1) => {
                t.tok("Monk", 1, (1, 1));
            }
            (63 | 85, 2) => assert_eq!(t.plus(bear()), 1),
            (67, 1) => assert_eq!(t.life().1, 19),
            (67, 2) => {
                t.cast(ROCK, BLANK());
                assert_eq!(t.plus(t.own(ROCK)), 1);
            }
            (68 | 70, _) => assert_eq!(t.stats(bear()), (4, 4)),
            (75, _) => assert_eq!(t.life(), (20 + chapter, 20 - chapter)),
            (84, _) => {
                assert_eq!(t.plus(bear()), chapter);
                assert!(t.kw(bear(), Vigilance));
            }
            (85, 1) => {
                assert_eq!(t.grave(A), 3);
                t.tok("Spirit", 1, (1, 1));
            }
            (87, _) => assert_eq!((t.life().0, t.ex(A)), (20 + chapter * 2, chapter as usize)),
            (88 | 89, 1) => {
                moved(&t.g, foe(), Exile);
            }
            (89, 2) => assert_eq!(t.grave(B), 1),
            (90, _) => assert_eq!(t.hand(A), chapter as usize * 2),
            (91, 1) => assert_eq!(t.hand(A), 2),
            (92, 1) => assert_eq!(t.ex(A), 3),
            (92, 2) => assert_eq!(t.g.player(A).pool.total(), 1),
            (93, 2) => assert_eq!((t.deck(A), t.deck(B)), (12, 12)),
            (94, _) => assert_eq!(t.grave(B), chapter as usize),
            (95, _) => assert_eq!(
                (t.grave(A), t.hand(A)),
                (chapter as usize, chapter as usize - 1)
            ),
            (96, 1) => {
                t.card("Plains");
            }
            (97, 1) => {
                assert_eq!((t.grave(A), t.grave(B)), (2, 1));
            }
            (98, 1) => {
                assert_eq!(t.own(BALOTH), foe());
                assert!(t.kw(foe(), Haste));
            }
            (98, 2) => {
                assert_eq!(t.foe(BALOTH), foe());
                assert_eq!(t.stats(bear()), (3, 2));
            }
            (102, _) => assert_eq!(t.token(B, "Rat").len(), chapter as usize),
            (107, 1) => {
                let id = t.foe("Bonesplitter");
                assert_eq!(t.stats(id), (0, 4));
                assert!(t.kw(id, Defender));
            }
            (107, 2) => {
                let id = t.tok("Dinosaur", 1, (3, 3));
                assert!(t.kw(id, Haste) && t.kw(id, Trample));
            }
            _ => {}
        }
    }
    t.next();
    let ex = t.g.obj(s).moved_to.expect("saga was not exiled");
    let id = moved(&t.g, ex, Battlefield);
    assert_eq!(t.name(id), FACES[i].1);
    assert_eq!(t.count(id, "LORE"), 0);
    assert_eq!(t.g.obj(id).controller, A);
    assert_ne!(s, id);
    if matches!(
        i,
        4 | 5 | 6 | 9 | 14 | 17 | 22 | 59 | 63 | 67 | 68 | 70 | 75 | 84 | 85 | 87..=98 | 102
    ) {
        back_combat(t.clone(), i, id);
    }
    if matches!(i, 75 | 94 | 97) {
        assert!(t.kw(id, Menace));
    }
    match i {
        4 => {
            t.next();
            let land = t.own("Forest");
            t.mana(land);
            assert!(t.g.obj(land).tapped);
            t.aim = O(land);
            t.attack(&[id]);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            t.run(Action::DeclareBlockers {
                blocks: vec![(foe(), id)],
            });
            assert!(!t.g.obj(land).tapped);
        }
        5 | 14 | 59 | 63 | 95 => {
            let (kw, pt) = match i {
                5 => (Flying, (2, 4)),
                14 => (FirstStrike, (2, 2)),
                59 => (Flying, (3, 3)),
                63 => (Flying, (2, 2)),
                _ => (Flying, (2, 3)),
            };
            assert!(t.kw(id, kw));
            assert_eq!(t.stats(id), pt);
        }
        6 => {
            assert_eq!(t.stats(id), (6, 6));
            assert!(t.kw(id, Flying) && t.kw(id, Trample));
        }
        9 => {
            t.card("Swamp");
            assert!(t.kw(id, Reach));
            assert_eq!(t.stats(id), (15, 15));
        }
        17 => {
            t.next();
            t.activate(id, one(O(bear())));
            let copy = *t
                .board(A, BEAR)
                .iter()
                .find(|&&x| t.g.obj(x).token)
                .unwrap();
            assert!(t.kw(copy, Haste));
            t.phase(A, Step::End);
            assert_eq!(t.board(A, BEAR), [bear()]);
        }
        22 => {
            t.next();
            t.attack(&[id]);
            t.post();
            assert_eq!(t.plus(id), 1);
        }
        67 | 84 | 98 => {
            assert!(t.kw(id, Haste));
            t.attack(&[id]);
            assert_eq!(t.g.obj(id).tapped, i != 84);
            t.post();
            assert_eq!(
                t.life().1,
                match i {
                    67 | 98 => 17,
                    _ => 15,
                }
            );
        }
        68 => {
            t.next();
            t.mana(id);
            assert_eq!(t.life().0, 19);
            assert_eq!(t.g.player(A).pool.total(), 1);
        }
        70 => assert_eq!(t.stats(id), (2, 2)),
        75 => {
            assert!(t.kw(id, Menace));
            assert_eq!(t.stats(id), (2, 2));
        }
        85 => {
            t.next();
            t.attack(&[id]);
            assert_eq!(t.ex(A), 1);
            t.tok("Spirit", 2, (1, 1));
        }
        87 => {
            t.allow_free_cast = true;
            t.cast("Murder", one(O(id)));
            assert_eq!(t.ex(A), 1);
            t.own(DRAKE);
        }
        88 => {
            assert!(t.kw(id, Defender));
            t.cast("Murder", one(O(id)));
            assert_eq!(t.deck(A), 13);
        }
        89 => {
            t.next();
            t.attack(&[id]);
            t.card(DRAKE);
            assert_eq!(t.stats(id), (9, 6));
        }
        90 => {
            t.cast(ROCK, BLANK());
            t.tok("Spirit", 1, (1, 1));
            kuruk_turn(t.clone(), id);
        }
        91 => {
            let land = t.own("Forest");
            assert!(t.kw(land, Trample) && t.kw(land, Hexproof));
            t.next();
            assert_eq!(t.g.legal_mana_actions(A, &|x| x == id).len(), 5);
            let n =
                t.g.permanents_of(A)
                    .iter()
                    .filter_map(|&x| t.g.card_view(x).power)
                    .max()
                    .unwrap() as u32;
            t.run(Action::ActivateMana {
                source: id,
                index: 0,
                color: Some(mtg_engine::mana::Color::R),
            });
            assert!(t.g.obj(id).tapped);
            assert_eq!(t.g.player(A).pool.counts(), [0, 0, 0, n, 0, 0]);
        }
        92 => {
            t.auto(id, 0);
            let dragon = t.tok("Dragon", 1, (4, 4));
            assert!(t.kw(dragon, Flying));
        }
        93 => {
            t.aim = O(bear());
            t.cast(ROCK, BLANK());
            assert_eq!(t.g.obj(bear()).zone, Battlefield);
            t.cast(ROCK, BLANK());
            moved(&t.g, bear(), Exile);
        }
        94 => {
            assert!(t.kw(id, Menace));
            t.next();
            t.attack(&[id]);
            assert_eq!(t.stats(id), (1, 4));
        }
        96 => {
            t.next();
            t.attack(&[id]);
            t.tok("Spirit", 1, (1, 1));
            assert!(!t.g.obj(id).tapped);
        }
        97 => {
            t.next();
            t.attack(&[id]);
            assert_eq!(t.g.player(A).pool.total(), 3);
        }
        102 => {
            assert_eq!(t.token(B, "Rat").len(), 0);
            t.tok("Rat", 2, (1, 1));
            assert!(t.kw(id, Haste) && t.kw(id, Flying));
        }
        107 => {
            moved(&t.g, b.foe("Bonesplitter"), Graveyard);
            t.mana(id);
            assert_eq!(t.g.player(A).pool.total(), 1);
        }
        _ => unreachable!(),
    }
}

fn walker(t: &mut Table, i: usize, s: ObjectId) {
    let bear = t.own(BEAR);
    let (front, back) = FACES[i];
    match i {
        1 => {
            t.auto(s, 1);
            assert_eq!(t.name(s), back);
            t.tok("Wolf", 1, (2, 2));
            t.next();
            t.act(s, 1, one(P(B)));
            assert_eq!(t.name(s), front);
            assert_eq!(t.life().1, 17);
        }
        2 => {
            t.auto(s, 1);
            t.tok("Wolf", 2, (2, 2));
            t.phase(B, Step::Main1);
            assert_eq!(t.name(s), front);
            t.phase(A, Step::Main1);
            assert_eq!(t.name(s), back);
            t.auto(s, 0);
            assert_eq!(t.g.player(A).pool.total(), 2);
        }
        19 => {
            let victim = t.foe(BEAR);
            t.activate(s, one(O(victim)));
            moved(&t.g, victim, Graveyard);
            assert_eq!(t.count(s, "LOYALTY"), 1);
            assert_eq!(t.name(s), back);
            t.next();
            t.auto(s, 0);
            let wolf = t.tok("Wolf", 1, (1, 1));
            assert!(t.kw(wolf, Keyword::Deathtouch));
        }
        76 => {
            t.act(s, 1, one(O(bear)));
            assert_eq!(t.stats(bear), (0, 2));
            t.next();
            assert_eq!(t.name(s), back);
            t.auto(s, 1);
            t.tok("Elk", 2, (3, 3));
        }
        _ => unreachable!(),
    }
}

fn opposing_shock(t: &mut Table, aim: Target) {
    t.phase(B, Step::Main1);
    t.run(Action::cast(t.find(B, SHOCK, Hand), vec![aim]));
}
fn cannot_respond(t: &mut Table) {
    t.me();
    t.play(Action::Pass);
    assert_eq!(t.g.pending().player(), Some(B));
    let id = t.find(B, SHOCK, Hand);
    assert!(!t
        .g
        .legal_actions_of_card(B, id)
        .iter()
        .any(|a| matches!(a, Action::Cast { .. })));
    t.phase(B, Step::Main1);
    assert!(t
        .g
        .legal_actions_of_card(B, id)
        .iter()
        .any(|a| matches!(a, Action::Cast { .. })));
}
fn modal_front(b: &Table, t: &mut Table, i: usize, s: ObjectId) {
    use Keyword::*;
    let bear = b.own(BEAR);
    let (front, back) = FACES[i];
    let start = t.clone();
    match i {
        0 => {
            assert_eq!(t.stats(s), (2, 2));
            t.cast(ROCK, BLANK());
            assert_eq!(t.stats(s), (1, 1));
        }
        3 => {
            assert!(t.kw(s, Trample));
            assert_eq!(t.stats(s), (8, 8));
        }
        7 => {
            t.cast(ROCK, BLANK());
            assert_eq!(t.g.player(A).pool.total(), 1);
            t.post();
            assert_eq!(t.g.player(A).pool.total(), 1);
        }
        8 => {
            let spider = t.own("Giant Spider");
            assert_eq!(t.stats(spider), (3, 5));
            t.cast("Murder", one(O(s)));
            assert_eq!(t.stats(spider), (2, 4));
            assert_eq!(t.life().0, 24);
        }
        10 => {
            t.next();
            t.activate(s, x(2));
            assert_eq!(t.deck(A), 13);
        }
        11 => {
            t.next();
            let ex = moved(&t.g, s, Exile);
            t.run(Action::PlayLand {
                card: t.card("Forest"),
                back: false,
            });
            assert_eq!(t.count(ex, "VOYAGE"), 1);
        }
        12 => {
            moved(&t.g, b.find(A, ROCK, Graveyard), Battlefield);
        }
        13 => {
            assert!(t.kw(s, Deathtouch));
            t.next();
            moved(&t.g, s, Graveyard);
            assert_eq!(t.hand(A), 2);
        }
        15 => {
            t.next();
            assert!(t.kw(s, Vigilance));
            assert_eq!(t.g.legal_mana_actions(A, &|x| x == s).len(), 5);
            t.mana(s);
            assert_eq!(t.g.player(A).pool.total(), 1);
        }
        16 => {
            assert!(t.kw(s, DoubleStrike));
            let card = t.find(A, DRAKE, Graveyard);
            t.aim = O(card);
            t.cast(BOLT, one(P(B)));
            moved(&t.g, card, Hand);
        }
        18 => {
            t.activate(s, BLANK());
            assert_eq!(t.stats(s), (4, 1));
        }
        20 => {
            let id = t.find(A, "Forest", Exile);
            t.auto(s, 0);
            assert_eq!(t.name(s), back);
            t.run(Action::PlayLand {
                card: id,
                back: false,
            });
            assert_eq!(t.plus(s), 1);
        }
        21 => {
            t.cast("Bonesplitter", BLANK());
            assert!(!t.kw(bear, DoubleStrike));
            t.activate(t.own("Bonesplitter"), one(O(bear)));
            assert!(t.kw(bear, DoubleStrike));
        }
        60 => {
            t.auto(s, 0);
            moved(&t.g, s, Hand);
            assert_eq!(t.grave(A), 1);
        }
        61 => cannot_respond(t),
        62 => {
            t.next();
            t.attack(&[s]);
            assert!(!t.g.obj(s).tapped);
        }
        64 => {
            t.next();
            t.activate(s, BLANK());
            assert_eq!(t.deck(A), 14);
            t.card("Island");
        }
        65 => {
            t.cast("Divination", BLANK());
            assert_eq!(t.deck(A), 13);
        }
        66 => {
            t.next();
            t.activate(s, BLANK());
            t.card("Isamaru, Hound of Konda");
        }
        69 => {
            let lands = t.board(A, "Terramorphic Expanse");
            t.auto(lands[0], 0);
            let mut miss = t.clone();
            miss.phase(A, Step::End);
            assert_eq!(miss.name(s), front);
            t.auto(lands[1], 0);
            t.phase(A, Step::End);
            assert_eq!(t.name(s), back);
        }
        71 => {
            opposing_shock(t, O(bear));
            assert_eq!(t.deck(A), 15);
            moved(&t.g, bear, Graveyard);
        }
        72 => assert_eq!(t.plus(bear), 1),
        73 => {
            t.cast(BOLT, one(P(B)));
            assert_eq!(t.stats(s), (4, 4));
            assert_eq!(t.plus(bear), 0);
        }
        74 => {
            t.next();
            t.prefer = DRAKE;
            t.attack(&[s]);
            t.post();
            assert_eq!(t.plus(s), 1);
            t.find(A, DRAKE, Graveyard);
        }
        77 => {
            t.auto(s, 0);
            t.tok("Pest", 1, (1, 1));
            assert_eq!(t.grave(A), 3);
        }
        78 => {
            let id = t.tok("Spider", 1, (2, 1));
            assert!(t.kw(id, Reach));
        }
        79 => {
            t.next();
            t.auto(s, 0);
            assert_eq!((t.deck(A), t.grave(A)), (14, 1));
        }
        80 => {
            t.phase(B, Step::Main1);
            let snow = t.find(B, "Snow-Covered Island", Hand);
            t.run(Action::PlayLand {
                card: snow,
                back: false,
            });
            let land = moved(&t.g, snow, Battlefield);
            assert!(t.g.obj(land).tapped);
        }
        81 => {
            t.auto(s, 0);
            assert_eq!((t.count(s, "LOYALTY"), t.life().1), (3, 19));
        }
        82 => {
            t.auto(s, 0);
            moved(&t.g, s, Exile);
            assert!(t.kw(bear, Indestructible));
            assert!(!t.kw(t.foe(BALOTH), Indestructible));
        }
        83 => {
            t.next();
            t.cast(ROCK, BLANK());
            t.auto(s, 0);
            assert_eq!(t.plus(t.own(ROCK)), 1);
            assert_eq!(t.plus(bear), 0);
        }
        86 => {
            t.cast("Mind Rot", one(P(B)));
            assert_eq!(t.board(A, BEAR).len(), 2);
            assert!(t.board(A, BEAR).iter().any(|&x| t.g.obj(x).owner == B));
        }
        99 => {
            t.next();
            t.activate(s, BLANK());
            t.card(ROCK);
        }
        100 => {
            t.cast(BOLT, one(O(t.foe(BEAR))));
            assert_eq!(t.life().1, 19);
        }
        101 => {
            moved(&t.g, b.find(A, "Divination", Graveyard), Exile);
            assert_eq!(t.plus(s), 2);
        }
        103 => {
            t.next();
            t.activate(s, BLANK());
            let ex = t.find(A, SHOCK, Exile);
            assert_eq!(t.count(ex, "HONE"), 3);
            t.next();
            assert_eq!(t.count(ex, "HONE"), 2);
        }
        104 => {
            let foe = t.foe(BEAR);
            t.cast(BOLT, one(O(foe)));
            moved(&t.g, foe, Exile);
            t.tok("Pest", 1, (1, 1));
        }
        105 => {
            moved(&t.g, b.find(B, BEAR, Hand), Exile);
            t.activate(s, x(2));
            assert_eq!(t.name(s), BEAR);
            assert_eq!(t.stats(s), (2, 2));
        }
        106 => {
            opposing_shock(t, P(A));
            assert_eq!(t.life(), (18, 18));
        }
        _ => unreachable!(),
    }
    if matches!(i, 10 | 12 | 20 | 61 | 65 | 72 | 73 | 74 | 78 | 99) {
        let mut p = start;
        p.auto(s, if matches!(i, 10 | 99) { 1 } else { 0 });
        assert_eq!(p.name(s), back);
        assert_eq!(p.g.obj(s).zone, Battlefield);
        assert_eq!(p.g.obj(s).card.name, front);
    }
}
fn modal_back(b: &Table, t: &mut Table, i: usize, s: ObjectId) {
    use Keyword::*;
    let bear = b.own(BEAR);
    match i {
        0 => {
            t.next();
            t.attack(&[s]);
            t.post();
            assert_eq!(t.life().1, 18);
            let id = moved(&t.g, s, Hand);
            assert_eq!(t.name(id), FACES[i].0);
        }
        3 => {
            let id = b.own(ROCK);
            assert_eq!(t.name(id), BEAR);
            assert_eq!(t.stats(id), (2, 2));
            t.next();
            assert_eq!(t.name(id), ROCK);
        }
        7 => {
            t.auto(s, 0);
            assert_eq!((t.ex(A), t.grave(A), t.deck(A)), (2, 1, 14));
        }
        8 => {
            assert_eq!((t.deck(A), t.life().0, t.hand(A)), (11, 5, 7));
        }
        10 => {
            t.cast(BOLT, one(O(s)));
            assert_eq!(t.plus(s), 1);
            assert_eq!(t.stats(s), (9, 9));
        }
        11 => {
            t.next();
            t.auto(s, 0);
            t.attack(&[s]);
            t.post();
            assert_eq!((t.life().1, t.ex(B)), (17, 3));
        }
        12 => {
            assert!(t.kw(s, Menace) && t.kw(s, Haste));
            t.attack(&[s]);
            moved(&t.g, bear, Graveyard);
            assert_eq!(t.deck(A), 14);
        }
        13 => {
            t.next();
            t.find(A, "Forest", Graveyard);
            assert_eq!(t.deck(A), 14);
        }
        15 => {
            t.next();
            assert_eq!(t.board(A, BEAR).len(), 2);
            assert_eq!(t.deck(A), 14);
        }
        16 => {
            moved(&t.g, b.foe(BALOTH), Graveyard);
            let id = t.tok("Avatar", 1, (3, 6));
            assert!(t.kw(id, Haste));
            t.attack(&[id]);
            assert_eq!(t.life().1, 17);
        }
        18 => cannot_respond(t),
        20 => {
            assert!(t.kw(s, Flying) && t.kw(s, Haste));
            t.cast("Light Up the Stage", BLANK());
            let card = t.find(A, "Forest", Exile);
            t.run(Action::PlayLand { card, back: false });
            assert_eq!(t.plus(s), 1);
        }
        21 => {
            t.activate(s, one(O(bear)));
            assert_eq!(t.stats(bear), (4, 2));
            assert!(t.kw(bear, Vigilance));
        }
        60 => {
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.g.permanents_of(A).len(), b.g.permanents_of(A).len() + 3);
        }
        61 => {
            t.cast(BOLT, one(O(s)));
            assert_eq!(t.life().1, 17);
            assert!(t.kw(s, Trample));
        }
        62 => {
            let card = t.find(A, "Snow-Covered Island", Graveyard);
            t.activate(s, one(O(card)));
            t.run(Action::PlayLand { card, back: false });
            let id = moved(&t.g, card, Battlefield);
            assert!(t.g.obj(id).tapped);
        }
        64 => {
            t.next();
            t.activate(s, x(2));
            assert_eq!(t.deck(A), 13);
            let ex = t.g.player(A).exile[0];
            assert_eq!(t.count(ex, "STUDY"), 1);
        }
        65 => {
            t.next();
            t.attack(&[s]);
            t.post();
            assert_eq!(t.life().1, 14);
            assert_eq!(t.deck(A), 13);
        }
        66 => {
            t.mana(s);
            assert_eq!(t.g.player(A).pool.total(), 1);
        }
        69 => {
            t.activate(s, BLANK());
            assert_eq!(t.life().0, 16);
            assert!(t.kw(s, Indestructible) && t.g.obj(s).tapped);
        }
        71 => {
            t.auto(s, 0);
            assert_eq!((t.deck(A), t.count(s, "LOYALTY")), (14, 6));
        }
        72 => {
            t.auto(s, 0);
            assert!(t.kw(s, Hexproof));
            assert_eq!(t.plus(s), 1);
            t.attack(&[s]);
            assert_eq!(t.plus(s), 2);
        }
        73 => {
            t.cast(BOLT, one(P(B)));
            assert_eq!(t.plus(bear), 1);
            assert_eq!(t.stats(s), (5, 5));
        }
        74 => {
            t.cast(
                "Tormenting Voice",
                Choices {
                    discard: vec![t.card(DRAKE)],
                    ..BLANK()
                },
            );
            let drake = t.find(A, DRAKE, Graveyard);
            let a = t
                .legal(drake)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .expect("mayhem");
            let old = t.tapped();
            t.run(a);
            assert_eq!(t.tapped(), old + 1);
            t.own(DRAKE);
        }
        77 => {
            assert_eq!(t.life(), (24, 24));
            assert_eq!(t.grave(A), 0);
            t.card(DRAKE);
        }
        78 => {
            assert!(t.kw(s, Reach) && t.kw(s, Vigilance));
            t.next();
            t.attack(&[s]);
            assert!(!t.g.obj(s).tapped);
            t.post();
            assert_eq!(t.life().1, 16);
        }
        79 => {
            assert_eq!(t.stats(bear), (2, 3));
            t.attack(&[bear]);
            assert!(t.g.obj(s).tapped && t.g.obj(bear).tapped);
            assert_eq!(t.stats(bear), (3, 2));
        }
        80 => {
            opposing_shock(t, P(A));
            assert_eq!(t.life().0, 19);
        }
        81 => {
            t.auto(s, 1);
            assert_eq!((t.hand(A), t.count(s, "LOYALTY")), (2, 1));
        }
        82 => {
            assert_eq!(t.own(BEAR), bear);
            moved(&t.g, b.own(ROCK), Graveyard);
            moved(&t.g, b.foe(BALOTH), Graveyard);
        }
        83 => {
            t.next();
            t.activate(s, one(O(bear)));
            assert_eq!((t.plus(bear), t.g.obj(bear).damage), (1, 2));
        }
        86 => {
            t.activate(s, one(P(B)));
            assert_eq!(t.life().1, 17);
            assert!(t.g.obj(s).tapped);
            t.auto(s, 1);
            assert!(!t.g.obj(s).tapped);
        }
        99 => {
            t.attack(&[s]);
            t.own("Bonesplitter");
            assert_eq!(t.stats(s), (7, 5));
        }
        100 => {
            let dog = t.own("Isamaru, Hound of Konda");
            t.activate(s, one(O(dog)));
            assert_eq!(t.stats(dog), (5, 2));
            t.activate(dog, one(P(B)));
            assert_eq!(t.life().1, 17);
            moved(&t.g, s, Hand);
        }
        101 => {
            moved(&t.g, b.foe(BEAR), Graveyard);
            assert_eq!(t.deck(A), 15);
            t.card("Forest");
        }
        103 => {
            t.next();
            assert_eq!(t.ex(B), 1);
            let id = t.find(B, "Plains", Exile);
            assert!(t.legal(id).is_empty());
        }
        104 => {
            t.cast("Revitalize", BLANK());
            assert_eq!(t.plus(bear), 1);
            assert_eq!(t.plus(s), 1);
            assert!(t.kw(bear, Trample));
        }
        105 => {
            t.auto(s, 0);
            assert_eq!((t.count(s, "LOYALTY"), t.ex(A), t.ex(B)), (7, 1, 1));
        }
        106 => {
            assert_eq!(t.life(), (23, 23));
            assert_eq!((t.deck(A), t.deck(B)), (14, 14));
            t.card("Forest");
            t.card(SHOCK);
        }
        _ => unreachable!(),
    }
}

// Check alternate actions in independent games. A hero's activated transformation
// must keep its object identity, unlike casting the reverse side from hand.
fn extra_face(mut t: Table, i: usize, id: ObjectId, reverse: bool) {
    secondary(t.clone(), i, id, reverse);
    if matches!((i, reverse), (12 | 74, true) | (86 | 104, false)) {
        assert!(t.kw(id, Keyword::Menace));
    }
    if i == 73 && reverse {
        assert!(t.kw(id, Keyword::Hexproof));
    }
    if i == 74 && !reverse {
        let mut attack = t.clone();
        attack.next();
        attack.attack(&[id, attack.own(BEAR)]);
        attack.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
        let blocker = attack.foe(BALOTH);
        assert!(attack
            .g
            .submit(
                B,
                Action::DeclareBlockers {
                    blocks: vec![(blocker, id)]
                }
            )
            .is_err());
        attack.run(Action::DeclareBlockers {
            blocks: vec![(blocker, attack.own(BEAR))],
        });
    }
    let bear = || t.own(BEAR);
    match (i, reverse) {
        (10 | 12 | 20 | 61 | 65 | 72 | 73 | 74 | 78 | 99, false) => {
            t.auto(id, usize::from(matches!(i, 10 | 99)));
            assert_eq!(t.name(id), FACES[i].1);
            assert_eq!(t.g.obj(id).zone, Battlefield);
            if i == 20 {
                let land = t.find(A, "Forest", Exile);
                t.run(Action::PlayLand {
                    card: land,
                    back: false,
                });
                assert_eq!(t.plus(id), 1);
            }
        }
        (1, false) => {
            let bear = bear();
            let (p, q) = t.stats(bear);
            t.act(id, 0, one(O(bear)));
            assert_eq!(t.stats(bear), (p + 2, q + 2));
            assert!(t.kw(bear, Keyword::Vigilance) && t.kw(bear, Keyword::Haste));
            t.next();
            assert_eq!(t.stats(bear), (p, q));
        }
        (2, false) => {
            t.auto(id, 1);
            t.next();
            t.auto(id, 1);
            assert_eq!(t.stats(id), (5, 5));
            assert!(t.kw(id, Keyword::Trample) && t.kw(id, Keyword::Indestructible));
        }
        (13, true) => {
            t.next();
            assert!(!t
                .legal(id)
                .iter()
                .any(|a| matches!(a, Action::Activate { .. })));
            t.next();
            let bad = t.find(A, "Forest", Graveyard);
            let forged = Choices {
                cost_picks: vec![vec![bad]],
                ..BLANK()
            };
            assert!(t
                .g
                .submit(
                    A,
                    Action::Activate {
                        source: id,
                        index: 0,
                        choices: forged
                    }
                )
                .is_err());
            assert_eq!(t.g.obj(bad).zone, Graveyard);
            let card = t.find(A, BEAR, Graveyard);
            let h = t.hand(A);
            let d = t.deck(A);
            t.play(Action::Activate {
                source: id,
                index: 0,
                choices: Choices {
                    cost_picks: vec![vec![card]],
                    ..BLANK()
                },
            });
            moved(&t.g, card, Exile);
            assert!(t.g.obj(id).tapped);
            assert_eq!(t.hand(A), h);
            t.settle();
            assert_eq!((t.hand(A), t.deck(A)), (h + 1, d - 1));
        }
        (19, false) => {
            let mut no_creature = t.clone();
            let own = bear();
            no_creature.activate(id, one(O(own)));
            moved(&no_creature.g, own, Graveyard);
            no_creature.next();
            assert_eq!(no_creature.name(id), FACES[i].1);
            let h = no_creature.hand(A);
            let d = no_creature.deck(A);
            no_creature.auto(id, 1);
            assert_eq!((no_creature.hand(A), no_creature.deck(A)), (h, d));
            moved(&no_creature.g, id, Graveyard);

            let victim = t.foe(BEAR);
            t.activate(id, one(O(victim)));
            t.next();
            t.auto(id, 0);
            t.next();
            let h = t.hand(A);
            let n = t.grave(A);
            let d = t.deck(A);
            t.prefer = BEAR;
            t.play(Action::Activate {
                source: id,
                index: 1,
                choices: BLANK(),
            });
            t.until(|g| {
                matches!(
                    g.pending(),
                    Decision::PickCards {
                        purpose: Purpose::Sacrifice,
                        ..
                    }
                )
            });
            t.play(Action::PickCards { cards: vec![own] });
            t.prefer = DRAKE;
            t.settle();
            moved(&t.g, own, Graveyard);
            t.card(DRAKE);
            assert_eq!(t.grave(A), n + 1);
            assert_eq!((t.hand(A), t.deck(A)), (h + 1, d - 1));
            t.next();
            t.auto(id, 0);
            t.next();
            t.auto(id, 0);
            t.next();
            let wolves = t.token(A, "Wolf");
            assert_eq!(wolves.len(), 3);
            t.auto(id, 2);
            for &x in &wolves {
                assert_eq!(t.stats(x), (2, 2));
                assert!(t.kw(x, Keyword::Trample));
            }
            t.phase(B, Step::Main1);
            for x in wolves {
                assert_eq!(t.stats(x), (1, 1));
                assert!(!t.kw(x, Keyword::Trample));
            }
        }
        (71, true) => {
            t.act(id, 1, one(O(t.find(A, DRAKE, Graveyard))));
            let x = t.own(DRAKE);
            assert!(t.kw(x, Keyword::Haste));
            t.next();
            moved(&t.g, x, Exile);
        }
        (76, false) => {
            t.act(id, 1, one(O(bear())));
            t.next();
            let deck = t.deck(A);
            t.auto(id, 0);
            assert_eq!(t.deck(A), deck - 3);
        }
        (79, false) => {
            t.next();
            let count = t.deck(A);
            t.allow_free_cast = true;
            t.auto(id, 1);
            assert_eq!(t.deck(A), count - 1);
        }
        (81, true) => {
            t.act(id, 0, one(O(bear())));
            assert_eq!(t.stats(t.own(BEAR)), (0, 2));
        }
        (105, true) => {
            let target = t.foe(BALOTH);
            t.act(id, 1, one(O(target)));
            moved(&t.g, target, Exile);
        }
        _ => {}
    }
}

fn kuruk_turn(mut t: Table, id: ObjectId) {
    let legal = |t: &Table| {
        t.legal(id)
            .iter()
            .any(|a| matches!(a, Action::Activate { index: 0, .. }))
    };
    assert_eq!(t.g.permanents_of(A).len(), 19);
    assert!(!legal(&t));
    let land =
        t.g.player(A)
            .hand
            .iter()
            .copied()
            .find(|&x| t.g.obj(x).def.types.has(CardType::Land))
            .unwrap();
    t.run(Action::PlayLand {
        card: land,
        back: false,
    });
    assert!(legal(&t));
    let turn = t.g.turn;
    t.auto(id, 0);
    assert_eq!(t.tapped(), 20);
    t.until(|g| g.turn != turn && g.step == Step::Main1 && quiet(g));
    assert_eq!(t.g.active, A);
    assert_eq!(t.tapped(), 0);
    assert!(!legal(&t));
    t.phase(B, Step::Main1);
}
fn teferi_paths(mut t: Table, id: ObjectId) {
    let mut draw = t.clone();
    let d = draw.deck(A);
    let grave = draw.grave(A);
    let h = draw.hand(A);
    draw.auto(id, 0);
    assert_eq!((draw.hand(A), draw.grave(A)), (h, grave + 2));
    assert_eq!(draw.count(id, "LOYALTY"), 5);
    assert_eq!(draw.deck(A), d - 2);
    let victim = t.foe(BALOTH);
    for _ in 0..3 {
        t.next()
    }
    t.cast(BEAR, BLANK());
    t.aim = O(victim);
    let n = t.deck(B);
    t.play(Action::Activate {
        source: id,
        index: 2,
        choices: BLANK(),
    });
    t.until(|g| matches!(g.pending(), Decision::PickCards { .. }));
    let Decision::PickCards {
        options, min, max, ..
    } = t.g.pending()
    else {
        unreachable!()
    };
    assert_eq!((min, max), (0, 4));
    let mut short = t.clone();
    short.run(Action::PickCards {
        cards: options[..3].to_vec(),
    });
    assert_eq!(short.g.obj(victim).zone, Battlefield);
    t.run(Action::PickCards {
        cards: options.clone(),
    });
    assert!(options.iter().all(|&x| t.g.obj(x).tapped));
    assert_eq!(t.count(id, "LOYALTY"), 1);
    moved(&t.g, victim, Library);
    assert_eq!(t.deck(B), n + 1);
}
fn cauldron_paths(row: &Value, db: &mut CardDb) {
    let mut spec = row["fixture"].clone();
    let name = FACES[77].0;
    spec["players"][0]["hand"] = serde_json::json!([name, name]);
    spec["players"][0]["graveyard"] = serde_json::json!([BEAR, ROCK, DRAKE, "Forest", "Island"]);
    spec["players"][1]["graveyard"] = serde_json::json!(["Swamp"]);
    let mut t = Table::new(
        mtg_engine::scenario::build(db, &serde_json::from_value(spec).unwrap()).unwrap(),
    );
    t.cast(name, BLANK());
    let id = t.own(name);
    let mut mill = t.clone();
    let d = mill.deck(B);
    mill.cast(
        name,
        Choices {
            face: Some(0),
            targets: vec![vec![]],
            ..BLANK()
        },
    );
    assert_eq!(mill.life(), (24, 24));
    mill.auto(id, 1);
    assert_eq!(mill.deck(B), d - 4);
    assert_eq!(mill.grave(B), 5);
    let ids = t.g.player(A).graveyard.clone();
    let selected = ids[..4].iter().copied().map(O).collect::<Vec<_>>();
    let mut wrong = selected.clone();
    wrong[0] = O(t.find(B, "Swamp", Graveyard));
    let use_cards = |targets| Action::Activate {
        source: id,
        index: 2,
        choices: Choices::targets(vec![targets]),
    };
    assert!(t.g.submit(A, use_cards(wrong)).is_err());
    assert!(t.g.submit(A, use_cards(selected[..3].to_vec())).is_err());
    let h = t.hand(A);
    t.run(use_cards(selected));
    for &x in &ids[..4] {
        moved(&t.g, x, Exile);
    }
    assert_eq!(t.g.obj(ids[4]).zone, Graveyard);
    assert_eq!(t.hand(A), h + 1);
}

// Accumulate loyalty through real turns. Check that the ultimate resolves
// even if paying the loyalty cost removes its source.
fn secondary(mut t: Table, i: usize, id: ObjectId, reverse: bool) {
    match (i, reverse) {
        (1, false) => {
            let bear = t.own(BEAR);
            t.auto(id, 1);
            let mut pump = t.clone();
            pump.next();
            pump.auto(id, 0);
            assert!(pump.kw(bear, Keyword::Trample));
            assert_eq!(pump.stats(bear), (3, 3));
            for _ in 0..3 {
                t.next();
                t.auto(id, 0);
            }
            t.next();
            assert_eq!(t.count(id, "LOYALTY"), 6);
            t.auto(id, 2);
            assert!(t.kw(bear, Keyword::Haste));
            t.activate(bear, one(P(B)));
            assert_eq!(t.life().1, 18);
        }
        (76, false) => {
            let bear = t.own(BEAR);
            for _ in 0..2 {
                t.act(id, 0, one(O(bear)));
                t.next();
                if t.count(id, "LOYALTY") < 6 {
                    t.next();
                }
            }
            t.auto(id, 2);
            assert!(t.kw(bear, Keyword::Vigilance) && t.kw(bear, Keyword::Hexproof));
            assert_eq!(t.stats(bear), (5, 5));
        }
        (81, true) => {
            let me = t.own(BEAR);
            let foe = t.foe(BALOTH);
            for _ in 0..3 {
                t.act(id, 0, one(O(me)));
                t.next();
            }
            t.act(id, 2, Choices::targets(vec![vec![O(me), O(foe)]]));
            moved(&t.g, me, Exile);
            moved(&t.g, foe, Exile);
            t.tok("Elemental", 1, (4, 4));
            assert_eq!(t.token(B, "Elemental").len(), 1);
        }
        (105, true) => {
            for _ in 0..2 {
                t.auto(id, 0);
                t.next();
            }
            let v = t.ex(A) + t.ex(B);
            let n = t.grave(A) + t.grave(B);
            let mana = t.g.player(A).pool.total();
            t.auto(id, 2);
            assert_eq!(t.g.player(A).pool.total(), mana + 3);
            assert_eq!(t.ex(A) + t.ex(B), v + n);
            assert_eq!(t.grave(A) + t.grave(B), 0);
        }
        _ => {}
    }
}
fn hand_support(i: usize, row: &Value, db: &mut CardDb) {
    let mut spec = row["fixture"].clone();
    let hand = spec["players"][0]["hand"].as_array_mut().unwrap();
    hand.extend([ROCK, BEAR, BOLT].map(Value::from));
    let mut t = Table::new(
        mtg_engine::scenario::build(db, &serde_json::from_value(spec).unwrap()).unwrap(),
    );
    let front = FACES[i].0;
    let back = FACES[i].1;
    let reverse = i == 71;
    t.cast(
        front,
        Choices {
            face: reverse.then_some(0),
            ..BLANK()
        },
    );
    let id = t.own(if reverse { back } else { front });
    match i {
        2 => {
            t.auto(id, 0);
            t.phase(B, Step::Main1);
            t.me();
            let m = t.card(ROCK);
            assert!(t.legal(m).iter().any(|a| matches!(a, Action::Cast { .. })));
            t.cast(ROCK, BLANK());
            let m = t.own(ROCK);
            assert_eq!(t.plus(m), 1);
        }
        20 => {
            t.auto(id, 0);
            let land = t.find(A, "Forest", Exile);
            t.run(Action::PlayLand {
                card: land,
                back: false,
            });
            t.cast("Light Up the Stage", BLANK());
            let creature = t.find(A, BEAR, Exile);
            let action = t
                .legal(creature)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .expect("exiled spell permission");
            t.run(action);
            assert_eq!(t.plus(id), 2);
            let old = t.ex(A);
            t.auto(id, 0);
            assert_eq!(t.ex(A), old + 1);
            assert_eq!(t.plus(id), 0);
        }
        71 => {
            t.prefer = ROCK;
            for _ in 0..2 {
                t.auto(id, 0);
                t.next();
            }
            t.auto(id, 2);
            let old = t.life().1;
            t.aim = P(B);
            t.cast(BEAR, BLANK());
            assert_eq!(t.life().1, old - 2);
        }
        81 => {
            for _ in 0..2 {
                t.auto(id, 0);
                t.next();
            }
            t.auto(id, 1);
            let old = t.life().1;
            t.aim = P(B);
            t.cast(BOLT, one(P(B)));
            assert_eq!(t.life().1, old - 6);
        }
        _ => unreachable!(),
    }
}

fn back_combat(mut t: Table, i: usize, id: ObjectId) {
    let face = t.g.characteristics(id);
    assert!(face.is(CardType::Creature));
    if matches!(i, 31 | 33 | 50 | 53 | 55 | 90..=93 | 97) {
        assert!(face
            .types
            .has_supertype(mtg_engine::card::Supertype::Legendary));
        assert_eq!(t.name(id), FACES[i].1);
    }
    t.next();
    if i == 88 {
        assert!(t.kw(id, Keyword::Defender));
        t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
        assert!(t
            .g
            .submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(id, P(B))]
                }
            )
            .is_err());
        return;
    }
    t.attack(&[id]);
    assert!(t.g.obj(id).tapped || t.kw(id, Keyword::Vigilance));
}
