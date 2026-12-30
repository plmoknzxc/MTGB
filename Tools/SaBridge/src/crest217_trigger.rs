//! Real cast, upkeep, combat, trigger and delayed resolution scenarios for batch 217.
use super::*;
wire_trigger_tests!();
#[path = "crest217_attack.rs"]
mod attack;
#[path = "crest217_counter.rs"]
mod counter;
#[path = "crest217_token.rs"]
mod token;
use mtg_engine::{decision::Opt, mana::Color, scenario, Event, Zone};
use mtg_engine::{
    Target::{Object as O, Player as P},
    Zone::{Battlefield, Exile, Graveyard, Hand, Library},
};
use serde_json::json;
const BEAR: &str = "Runeclaw Bear";
const MEM: &str = "Memnite";
const BAL: &str = "Rumbling Baloth";
const DRAKE: &str = "Wind Drake";
const R: &str = "Mountain";
const I: &str = "Island";
const W: &str = "Plains";
const S: &str = "Swamp";
const F: &str = "Forest";
const SH: &str = "Shock";
const G: &str = "Giant Growth";

#[allow(dead_code)]
#[derive(Clone)]
struct Test {
    g: Game,
    events: Vec<Event>,
    aim: Target,
    prefer: &'static str,
    all: bool,
    yes: bool,
    count: Option<usize>,
}
fn ready(g: &Game) -> bool {
    matches!(g.pending(), Decision::Priority { .. })
        && g.stack.is_empty()
        && g.cast_window().is_none()
}
#[allow(dead_code)]
impl Test {
    fn enemy(&mut self, id: ObjectId) {
        self.until(|g| g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. }));
        self.run(Action::DeclareAttackers {
            attackers: vec![(id, P(A))],
        })
    }
    fn block(&mut self, id: ObjectId, att: ObjectId) {
        self.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
        self.run(Action::DeclareBlockers {
            blocks: vec![(id, att)],
        });
    }
    fn all_tokens(&self, p: PlayerId) -> Vec<ObjectId> {
        self.g
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.g.obj(x).token && self.g.obj(x).controller == p)
            .collect()
    }
    fn armed(&self, p: PlayerId) -> usize {
        self.g
            .battlefield
            .iter()
            .filter(|&&x| self.g.is_creature(x) && self.g.obj(x).controller == p)
            .count()
    }
    fn amount(&self, p: PlayerId, z: Zone) -> usize {
        let pl = self.g.player(p);
        match z {
            Library => pl.library.len(),
            Hand => pl.hand.len(),
            Graveyard => pl.graveyard.len(),
            Exile => pl.exile.len(),
            _ => unreachable!(),
        }
    }
    fn va(&self, id: ObjectId) -> i32 {
        self.g.obj(id).counters.values().sum::<i32>()
    }
    fn hp(&self, p: PlayerId) -> i32 {
        self.g.player(p).life
    }
    fn spell_mana(&self) -> usize {
        self.g
            .battlefield
            .iter()
            .filter(|&&id| self.g.obj(id).controller == A && self.g.obj(id).tapped)
            .count()
    }

    fn submit(&mut self, a: Action) {
        let p = self.g.pending().player().unwrap();
        self.events.extend(
            self.g
                .submit(p, a.clone())
                .unwrap_or_else(|e| panic!("{p:?} {a:?}: {e:?}")),
        );
    }
    fn until(&mut self, done: impl Fn(&Game) -> bool) {
        for _ in 0..1200 {
            if done(&self.g) {
                return;
            }
            let a = match self.g.pending() {
                Decision::PickOptions {
                    options, min: 2, ..
                } if options.iter().all(|v| matches!(v, Opt::Color(_))) => {
                    Action::PickOptions { picks: vec![0, 3] }
                }
                Decision::PickCards {
                    purpose: Purpose::CastCard,
                    min: 0,
                    ..
                } if self
                    .events
                    .iter()
                    .filter(|e| matches!(e, Event::SpellCast { .. }))
                    .count()
                    >= 3
                    && self.prefer == "stop" =>
                {
                    Action::PickCards { cards: vec![] }
                }
                Decision::Arrange {
                    cards,
                    purpose: Purpose::Surveil,
                    ..
                } if self.all => Action::Arrange {
                    piles: vec![vec![], cards],
                },
                Decision::NameCard { .. } if !self.prefer.is_empty() => Action::NameCard {
                    name: self.prefer.into(),
                },
                Decision::PickOptions { options, max, .. }
                    if options.iter().all(|o| matches!(o, Opt::Mode(_)))
                        && self.count.is_some() =>
                {
                    Action::PickOptions {
                        picks: if self.all {
                            (0..max).collect()
                        } else {
                            vec![self.count.unwrap()]
                        },
                    }
                }
                Decision::PickNumber { min, max, .. } if self.count.is_some() => {
                    Action::PickNumber {
                        n: (self.count.unwrap() as i32).clamp(min, max),
                    }
                }
                Decision::PickOptions { options, .. }
                    if options.iter().any(|o| matches!(o, Opt::Destination { .. })) =>
                {
                    Action::PickOptions {
                        picks: vec![usize::from(self.yes && options.len() > 1)],
                    }
                }
                Decision::PickOptions {
                    purpose: Purpose::Optional | Purpose::PayCost,
                    ..
                } => Action::yes(self.yes),
                Decision::PickOptions { options, .. }
                    if options
                        .iter()
                        .any(|o| matches!(o, Opt::Subtype(_) | Opt::Color(_))) =>
                {
                    let pick = options
                        .iter()
                        .position(|o| match o {
                            Opt::Subtype(x) => x == self.prefer,
                            Opt::Color(c) => *c == Color::R,
                            _ => false,
                        })
                        .unwrap_or(0);
                    Action::PickOptions { picks: vec![pick] }
                }
                Decision::Priority { .. } if self.g.cast_window().is_some() => {
                    let w = self.g.cast_window().unwrap();
                    let p = self.g.pending().player().unwrap();
                    self.g.legal_actions_of_card(p,w.card).into_iter().find(|a|matches!(a,Action::Cast{choices,..} if choices.targets.is_empty()||choices.targets.iter().flatten().any(|x|*x==self.aim))).unwrap_or(Action::Pass)
                }
                Decision::PickTargets {
                    mut options,
                    min,
                    max,
                    ..
                } => {
                    options.sort_by_key(|x| *x != self.aim);
                    options.truncate(if self.all { max } else { min.max(1).min(max) });
                    Action::PickTargets { targets: options }
                }
                Decision::PickCards {
                    mut options,
                    min,
                    max,
                    ..
                } => {
                    options.sort_by_key(|&id| self.g.obj(id).card.name != self.prefer);
                    options.truncate(self.count.unwrap_or(max).max(min).min(max));
                    Action::PickCards { cards: options }
                }
                _ => scenario::default_answer(&self.g).unwrap().1,
            };
            self.submit(a);
        }
        panic!("stalled {:?}", self.g.pending())
    }
    fn phase(&mut self, p: PlayerId, s: Step) {
        self.until(|g| g.active == p && g.step == s && ready(g))
    }
    fn next(&mut self) {
        self.phase(B, Step::Main1);
        self.phase(A, Step::Main1)
    }
    fn up(&mut self) {
        self.phase(B, Step::Main1);
        self.phase(A, Step::Upkeep)
    }
    fn end(&mut self) {
        self.phase(A, Step::End)
    }
    fn run(&mut self, a: Action) {
        self.submit(a);
        self.until(ready)
    }
    fn cast_x(&mut self, id: ObjectId, x: u32) {
        let mut a = Action::cast(id, vec![]);
        if let Action::Cast { choices, .. } = &mut a {
            choices.x = x
        }
        self.run(a)
    }
    fn free(&mut self, id: ObjectId) {
        let a = self
            .legal(id)
            .into_iter()
            .find(|a| matches!(a, Action::Cast { .. }))
            .unwrap();
        self.run(a)
    }
    fn kick(&mut self, id: ObjectId) {
        let a = self
            .legal(id)
            .into_iter()
            .find(|a| matches!(a,Action::Cast{choices,..}if choices.kicked))
            .unwrap();
        self.run(a)
    }
    fn mask(&mut self, id: ObjectId) -> ObjectId {
        let a = self
            .legal(id)
            .into_iter()
            .find(|a| matches!(a,Action::Cast{choices,..}if choices.face_down))
            .unwrap();
        self.run(a);
        let x = *self.g.battlefield.last().unwrap();
        assert!(self.g.is_face_down(x));
        x
    }
    fn flip(&mut self, id: ObjectId) -> ObjectId {
        let x = self.mask(id);
        self.act(x);
        assert!(!self.g.is_face_down(x));
        x
    }
    fn cast(&mut self, id: ObjectId) {
        self.run(Action::cast(id, vec![]))
    }
    fn land(&mut self, id: ObjectId) {
        self.run(Action::PlayLand {
            card: id,
            back: false,
        })
    }
    fn spell(&mut self, id: ObjectId, x: Target) {
        self.run(Action::cast(id, vec![x]))
    }
    fn add(&mut self, db: &mut mtg_engine::CardDb, p: PlayerId, n: &str, z: Zone) -> ObjectId {
        let c = self
            .g
            .create_card(p, db.get(n).unwrap_or_else(|_| panic!("no helper {n}")), z);
        self.g.refresh();
        c
    }
    fn find(&self, p: PlayerId, n: &str) -> ObjectId {
        *self
            .g
            .battlefield
            .iter()
            .find(|&&id| self.g.obj(id).controller == p && self.name(id) == n)
            .unwrap_or_else(|| panic!("missing {n}"))
    }
    fn name(&self, c: ObjectId) -> &str {
        &self.g.obj(c).card.name
    }
    fn count(&self, z: &[ObjectId], n: &str) -> usize {
        z.iter().filter(|&&id| self.name(id) == n).count()
    }
    fn check(&self, id: ObjectId, z: Zone) {
        assert_eq!(self.g.obj(id).zone, z);
        assert!(self.g.obj(id).moved_to.is_none());
    }
    fn last(&self, mut id: ObjectId) -> ObjectId {
        while let Some(v) = self.g.obj(id).moved_to {
            id = v
        }
        id
    }
    fn still(&self, id: ObjectId) {
        assert!(self.g.battlefield.contains(&id), "{} absent", self.name(id))
    }
    fn held(&self, p: PlayerId, n: &str) {
        assert!(
            self.count(&self.g.player(p).hand, n) > 0,
            "missing {n} in hand"
        )
    }
    fn pt(&self, id: ObjectId, p: i32, t: i32) {
        self.still(id);
        let v = self.g.card_view(id);
        assert_eq!((v.power, v.toughness), (Some(p), Some(t)), "{}", v.name)
    }
    fn pow(&self, id: ObjectId) -> i32 {
        self.g.card_view(id).power.unwrap()
    }
    fn kw(&self, id: ObjectId, k: &str) -> bool {
        self.g
            .card_view(id)
            .keywords
            .iter()
            .any(|x| format!("{x:?}") == k)
    }
    fn has(&self, id: ObjectId, k: &str) {
        assert!(self.kw(id, k), "{} has no {k}", self.name(id))
    }
    fn kind(&self, id: ObjectId, k: &str) -> bool {
        self.g.characteristics(id).types.has_subtype(k)
    }
    fn tokens(&self, k: &str, n: usize) -> Vec<ObjectId> {
        let v: Vec<_> = self
            .g
            .battlefield
            .iter()
            .copied()
            .filter(|&id| {
                self.g.obj(id).token && self.g.obj(id).controller == A && self.kind(id, k)
            })
            .collect();
        assert_eq!(v.len(), n, "tokens {k}");
        v
    }
    fn token(&self, k: &str, p: i32, d: i32) -> ObjectId {
        let id = self.tokens(k, 1)[0];
        self.pt(id, p, d);
        id
    }
    fn life(&self, a: i32, b: i32) {
        assert_eq!((self.g.player(A).life, self.g.player(B).life), (a, b))
    }
    fn tap(&self, id: ObjectId, on: bool) {
        self.still(id);
        assert_eq!(self.g.obj(id).tapped, on)
    }
    fn ctr(&self, id: ObjectId, v: i32) {
        self.still(id);
        assert_eq!(self.g.obj(id).counters.values().sum::<i32>(), v)
    }
    fn hand(&self, p: PlayerId) -> usize {
        self.g.player(p).hand.len()
    }
    fn hands(&self, a: usize, b: usize) {
        assert_eq!((self.hand(A), self.hand(B)), (a, b))
    }
    fn lib(&self, p: PlayerId) -> usize {
        self.g.player(p).library.len()
    }
    fn dead(&self, p: PlayerId, n: &str) {
        assert!(self.count(&self.g.player(p).graveyard, n) > 0)
    }
    fn legal(&self, id: ObjectId) -> Vec<Action> {
        self.g
            .legal_actions_of_card(self.g.pending().player().unwrap(), id)
    }
    fn can(&self, id: ObjectId) -> bool {
        self.legal(id)
            .iter()
            .any(|a| matches!(a, Action::Cast { .. } | Action::PlayLand { .. }))
    }
    fn mana(&mut self, id: ObjectId) {
        let a = self
            .g
            .legal_mana_actions(A, &|x| x == id)
            .into_iter()
            .next()
            .unwrap();
        self.run(a);
        self.tap(id, true);
    }
    fn act(&mut self, id: ObjectId) {
        let a = self
            .legal(id)
            .into_iter()
            .find(|a| matches!(a, Action::Activate { .. } | Action::ActivateMana { .. }))
            .expect("missing activation");
        self.run(a)
    }
    fn equip(&mut self, id: ObjectId, to: ObjectId) {
        let a=self.legal(id).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets.iter().flatten().any(|&x|x==O(to)))).expect("cannot equip");
        self.run(a);
        assert_eq!(self.g.obj(id).attached_to, Some(to))
    }
    fn group(&mut self, ids: &[ObjectId]) {
        self.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
        self.run(Action::DeclareAttackers {
            attackers: ids.iter().map(|&id| (id, P(B))).collect(),
        })
    }
    fn attack(&mut self, id: ObjectId) {
        self.group(&[id])
    }
    fn hit(&mut self, id: ObjectId) {
        self.attack(id);
        self.phase(A, Step::Main2)
    }
    fn blocks(&mut self, att: ObjectId, def: ObjectId) -> bool {
        self.until(|g| {
            matches!(g.pending(), Decision::DeclareBlockers { .. }) || g.step == Step::Main2
        });
        if self.g.step == Step::Main2 {
            return false;
        }
        self.g
            .clone()
            .submit(
                B,
                Action::DeclareBlockers {
                    blocks: vec![(def, att)],
                },
            )
            .is_ok()
    }
}
#[allow(unused_variables)]
pub(crate) fn check(_: Game, row: &Value, db: &mut mtg_engine::CardDb) {
    for four in [false, true] {
        check_table(row, db, four);
    }
}
fn check_table(row: &Value, db: &mut mtg_engine::CardDb, four: bool) {
    let n = row["name"].as_str().unwrap();
    let top = [F, I, R, W, S].repeat(6);
    let a = [F, W, I, R, S, "Wastes"].repeat(4);
    let mut spec = json!({"name":"mechanic","start":{"turn":5,"active":0,"phase":"main1"},"players":[{"life":40,"library":top,"battlefield":a},{"life":40,"library":top,"battlefield":[F,R,W,I,S]}]});

    if n.starts_with("Breena,") {
        spec["players"]
            .as_array_mut()
            .unwrap()
            .push(json!({"life":39,"library":top}));
    }
    if n == "Elderscale Wurm" {
        spec["players"][0]["life"] = json!(5);
    }
    if matches!(n, "Ezio Auditore da Firenze" | "Lurking Jackals") {
        spec["players"][1]["life"] = json!(9);
    }
    if matches!(n, "Catharsis" | "Emptiness") {
        spec["players"][0]["battlefield"] = json!([W; 9].to_vec());
    }
    if n == "Deceit" {
        spec["players"][0]["battlefield"] = json!([I; 9].to_vec());
    }
    if n == "Wistfulness" {
        spec["players"][0]["battlefield"] = json!([F; 9].to_vec());
    }
    if n == "Lim-Dûl's Hex" {
        spec["players"][0]["battlefield"] = json!([]);
        spec["players"][1]["battlefield"] = json!([]);
    }
    if n == "Underbridge Warlock" {
        spec["players"][0]["battlefield"] = json!([W, F, R, I, S].repeat(9));
    }
    if matches!(
        n,
        "Portal Mage"
            | "Portal Manipulator"
            | "Tuvok, Chief Tactical Officer"
            | "Windshaper Planetar"
    ) {
        spec["players"]
            .as_array_mut()
            .unwrap()
            .push(json!({"life":40,"library":top}));
    }

    if four {
        while spec["players"].as_array().unwrap().len() < 4 {
            spec["players"]
                .as_array_mut()
                .unwrap()
                .push(json!({"life":40,"library":vec!["Forest";50]}));
        }
    }
    let scenario_life: Vec<i32> = spec["players"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["life"].as_i64().unwrap() as i32)
        .collect();
    let mut t = Test {
        g: scenario::build(db, &serde_json::from_value(spec).unwrap()).unwrap(),
        events: vec![],
        aim: P(B),
        prefer: "",
        all: false,
        yes: true,
        count: None,
    };
    let c = PlayerId(2);
    let d = PlayerId(3);
    if four {
        t.g.set_commander_rules(mtg_engine::seat::CommanderRules::COMMANDER);
        assert_eq!(t.g.opponents(A).len(), 3);
        // Commander initialization resets all life totals. Restore the case-specific
        // turn-five handicap after selecting the format.
        for player in [A, B, c, d] {
            let life = scenario_life[player.0 as usize];
            if life != 40 {
                t.g.dev(mtg_engine::DevOp::Life { player, life }).unwrap();
                t.g.refresh();
            }
            assert_eq!(t.hp(player), life);
        }
    }
    if matches!(
        n,
        "Darigaaz, Shivan Champion"
            | "Darksteel Hydra"
            | "Dragonfly Pilot"
            | "Euru, Acorn Scrounger"
            | "Glimmer Hoarder"
            | "Graven Archfiend"
            | "High Marshal Arguel"
            | "Mothlight Processionist"
            | "Norn's Fetchling"
            | "Oracle of the Alpha"
            | "Outfitted Jouster"
            | "Predatory Sludge"
            | "Preponderant Pearl"
            | "Protean War Engine"
            | "Rusko, Clockmaker"
            | "Salacinder and Soot, Rascals"
            | "Sandcloud Harbinger"
            | "Sanguine Soothsayer"
            | "Spotlight Falcon"
            | "Fear of Change"
            | "Drover of the Swine"
            | "Grizzled Huntmaster"
            | "Nantuko Slicer"
            | "The Duke of Midrange"
            | "Urza's Construction Drone"
    ) {
        use std::sync::{Arc, OnceLock};
        static INDEX: OnceLock<Arc<mtg_engine::db::CardLibrary>> = OnceLock::new();
        let index = INDEX
            .get_or_init(|| Arc::new(mtg_engine::db::CardLibrary::new(mtgb_sa::catalog_db(&[]))));
        t.g.set_card_library(index.clone());
    }
    if matches!(
        n,
        "Roxi, Publicist to the Stars"
            | "Goblin Airbrusher"
            | "Make a _____ Splash"
            | "_____ Balls of Fire"
            | "_____ _____ Rocketship"
            | "Wee Champion"
    ) {
        use mtg_engine::card::seat::{StickerKind, StickerSpec};
        let name = !matches!(n, "Roxi, Publicist to the Stars" | "Goblin Airbrusher");
        t.g.seat.sticker_sheets.insert(
            A,
            vec![vec![mtg_engine::seat::sticker::StickerEntry {
                used: false,
                spec: StickerSpec {
                    kind: if name {
                        StickerKind::Name
                    } else {
                        StickerKind::Art
                    },
                    word: name.then(|| "Jetpack".to_owned()),
                    text: "Jetpack".into(),
                    tickets: 0,
                    pt: None,
                    keywords: vec![],
                    activated: vec![],
                    mana_abilities: vec![],
                    triggers: vec![],
                    statics: vec![],
                },
            }]],
        );
    }
    if n == "Draconian Gate-Bot" {
        db.add_custom_card(
            "Name:Trial Attraction\nManaCost:no cost\nTypes:Artifact Attraction\nOracle:\n",
        );
    }
    if n == "Hex, Kellan's Companion" {
        db.add_custom_card("Name:Adventuring Fae\nManaCost:1 U\nTypes:Creature Faerie\nPT:2/2\nAlternateMode:Adventure\nOracle:\nALTERNATE\nName:Journey\nManaCost:U\nTypes:Instant Adventure\nA:SP$ Draw | NumCards$ 1\nOracle:Draw a card.");
    }
    if n == "Tom Bombadil" {
        db.add_custom_card("Name:Raft Saga\nManaCost:1 W\nTypes:Enchantment Saga\nK:Chapter:1:First\nSVar:First:DB$ GainLife | Defined$ You | LifeAmount$ 1\nOracle:\n");
    }
    if n == "Ghostly Keybearer" {
        db.add_custom_card("Name:Trial Hall\nManaCost:1 W\nTypes:Enchantment Room\nAlternateMode:Split\nOracle:\nALTERNATE\nName:Trial Door\nManaCost:2 G\nTypes:Enchantment Room\nOracle:\n");
    }
    if n == "High Marshal Arguel" {
        db.add_custom_card(
            "Name:Arguel's Blood Fast\nManaCost:1 B\nTypes:Legendary Enchantment\nOracle:\n",
        );
        db.add_custom_card(
            "Name:Temple of Aclazotz\nManaCost:no cost\nTypes:Legendary Land\nOracle:\n",
        );
    }
    attack::check(&mut t, n, db);
    counter::check(&mut t, n, db);
    token::check(&t, n, db);
    match n {
        "\"Name Sticker\" Goblin" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::DiceRolled { .. })));
            assert!(t.g.player(A).pool.total() >= 4);
        }
        "Aang, the Last Airbender" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Exile);
            let l = t.add(db, A, "Introduction to Prophecy", Hand);
            t.cast(l);
            t.has(x, "Lifelink");
            t.phase(B, Step::Main1);
            assert!(!t.kw(x, "Lifelink"));
        }
        "Aboleth Spawn" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Elvish Visionary", Hand);
            t.phase(B, Step::Main1);
            t.cast(y);
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.hand(B), 2);
        }
        "Abomination" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            t.block(z, x);
            t.phase(A, Step::Main2);
            t.check(t.last(z), Graveyard);
        }
        "Absolving Lammasu" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert_eq!(t.hp(A), 43);
            t.has(z, "Menace");
        }
        "Absorbing Man" => {
            let x = t.add(db, A, n, Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            t.aim = O(m);
            t.next();
            assert!(t.kind(x, "Construct"));
        }
        "Act of Authority" => {
            let z = t.add(db, B, "Memnite", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Exile);
        }
        "Aeon Chronicler" => {
            let y = t.add(db, A, "Forest", Hand);
            let x = t.add(db, A, n, Hand);
            let mut u = t
                .legal(x)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            if let Action::Activate { choices, .. } = &mut u {
                choices.x = 1
            };
            t.run(u);
            assert!(t.va(t.last(x)) == 1);
            t.up();
            assert_eq!(t.hand(A), 2);
            t.check(t.last(x), Battlefield);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::SpellCast { .. })));
        }
        "Aether Revolt" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Attune with Aether", Hand);
            t.cast(y);
            assert_eq!(t.hp(B), 38);
        }
        "Afiya Grove" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(x), 3);
            t.up();
            assert_eq!(t.va(y), 1);
            assert_eq!(t.va(x), 2);
        }
        "Agrus Kos, Spirit of Justice" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.has(z, "Menace");
        }
        "Airbender Ascension" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Exile);
        }
        "Aisling Leprechaun" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Memnite", Battlefield);
            t.group(&[x]);
            t.block(z, x);
            assert!(format!("{:?}", t.g.characteristics(z).colors).contains("G"));
        }
        "Akoum Hellkite" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Mountain", Hand);
            t.land(f);
            assert_eq!(t.hp(B), 38);
        }
        "Akroma, Vision of Ixidor" => {
            let x = t.add(db, A, n, Battlefield);
            let d = t.add(db, A, "Wind Drake", Battlefield);
            t.phase(A, Step::BeginCombat);
            t.pt(d, 3, 3);
        }
        "Alacrian Armory" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Smuggler's Copter", Battlefield);
            t.aim = O(y);
            t.phase(A, Step::BeginCombat);
            assert!(t.g.is_creature(y));
        }
        "Alania, Divergent Storm" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.hp(B), 36);
            assert_eq!(t.hand(B), 1);
        }
        "Altaïr Ibn-La'Ahad" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Royal Assassin", Graveyard);
            t.group(&[x]);
            t.check(t.last(y), Exile);
            assert_eq!(t.all_tokens(A).len(), 1);
        }
        "Ana Sanctuary" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let d = t.add(db, A, "Wind Drake", Battlefield);
            t.aim = O(y);
            t.up();
            assert_eq!(t.pow(y), 3);
        }
        "Anax and Cymede & Kynaios and Tiro" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Giant Growth", Hand);
            t.spell(q, O(x));
            assert_eq!(t.hand(B), 1);
            assert!(t.events.iter().any(|e| matches!(e, Event::Drew { .. })));
        }
        "Ancient Adamantoise" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            t.check(t.last(x), Exile);
            let q = t.tokens("Treasure", 10);
        }
        "Ancient Cellarspawn" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Rune-Scarred Demon", Hand);
            t.cast(y);
            assert_eq!(t.hp(B), 39);
        }
        "Andúril, Flame of the West" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.equip(x, y);
            t.group(&[y]);
            let q = t.tokens("Spirit", 2);
        }
        "Angel of Destiny" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.hit(y);
            assert_eq!(t.hp(A), 42);
            assert_eq!(t.hp(B), 40);
        }
        "Angel of Eternal Dawn" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.g.day_night.day == Some(true));
        }
        "Animate Dead" => {
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            t.check(t.last(y), Battlefield);
            let u = t.find(A, "Runeclaw Bear");
            t.pt(u, 1, 2);
        }
        "Ant-Man, Colony Commander" => {
            let x = t.add(db, A, n, Battlefield);
            t.aim = O(x);
            t.group(&[x]);
            assert_eq!(t.va(x), 1);
            let q = t.tokens("Insect", 1);
        }
        "Appa, Steadfast Guardian" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
        }
        "Aragorn, the Uniter" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.hp(B), 35);
        }
        "Archery Training" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            t.up();
            assert_eq!(t.va(x), 1);
        }
        "Archmage Ascension" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Divination", Hand);
            t.free(q);
            t.end();
            assert_eq!(t.va(x), 1);
        }
        "Archmage's Newt" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Shock", Graveyard);
            t.aim = O(y);
            t.hit(x);
            assert!(t.can(t.last(y)));
        }
        "Archon of Coronation" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::BecameMonarch { .. })));
        }
        "Ardyn, the Usurper" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            t.aim = O(y);
            t.phase(A, Step::BeginCombat);
            t.check(t.last(y), Exile);
            let q = t.tokens("Demon", 1);
        }
        "Armored Kincaller" => {
            let y = t.add(db, A, "Colossal Dreadmaw", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hp(A), 43);
        }
        "Arni Metalbrow" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let u = t.add(db, A, "Memnite", Hand);
            t.group(&[y]);
            t.check(t.last(u), Battlefield);
        }
        "Arteeoh, Dread Scavenger" => {
            let x = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Bonesplitter", Battlefield);
            let z = t.add(db, B, "Memnite", Battlefield);
            t.hit(x);
            assert_eq!(t.g.obj(t.last(a)).controller, B);
            assert_eq!(t.g.obj(t.last(z)).controller, A);
        }
        "Arterial Alchemy" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Blood", if four { 3 } else { 1 });
        }
        "Artifact Possession" => {
            let y = t.add(db, A, "Sol Ring", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            t.mana(y);
            assert_eq!(t.hp(A), 38);
        }
        "As Luck Would Have It" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Contact Other Plane", Hand);
            t.cast(y);
            assert!(t.va(x) > 0);
        }
        "Ashnod the Uncaring" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Mind Stone", Battlefield);
            t.act(y);
            assert_eq!(t.hand(A), 2);
        }
        "Assassin Gauntlet" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.tap(z, true);
            assert_eq!(t.pow(y), 3);
        }
        "Assaultron Dominator" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 2);
        }
        "Assimilation Assessor" => {
            let z = t.add(db, B, "Runeclaw Bear", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Exile);
        }
        "Attentive Skywarden" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Progenitor Exarch", Hand);
            t.cast_x(y, 1);
            let q = t.tokens("Incubator", 1);
            let u = q[0];
            t.aim = O(u);
            t.hit(x);
            assert!(t.g.is_creature(u));
        }
        "Aurification" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.enemy(z);
            t.phase(B, Step::End);
            assert_eq!(t.va(z), 1);
            t.has(z, "Defender");
        }
        "Aurora Shifter" => {
            let x = t.add(db, A, n, Battlefield);
            let baseline = t.pow(x);
            t.hit(x);
            assert!(t.g.player(A).counters.values().sum::<i32>() == baseline);
        }
        "Avatar of Burgeoning Echoes" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Hand);
            t.land(f);
            let q = t.tokens("Jace", 1);
        }
        "Aven Mimeomancer" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            t.up();
            assert_eq!(t.va(y), 1);
            t.pt(y, 3, 1);
        }
        "Awestruck Cygnet" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Wind Drake", Hand);
            t.free(q);
            let q = t.add(db, A, "Wind Drake", Hand);
            t.free(q);
            let q = t.add(db, A, "Wind Drake", Hand);
            t.free(q);
            t.pt(x, 4, 4);
        }
        "Axavar, Fate Thief" => {
            let x = t.add(db, A, n, Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            let y = t.add(db, A, "Rumbling Baloth", Hand);
            let z = t.add(db, B, "Runeclaw Bear", Library);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(m));
            t.end();
            t.check(t.last(y), Graveyard);
            t.check(t.last(z), Exile);
        }
        "Axis of Mortality" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.up();
            assert_eq!(t.hp(A), 38);
            assert_eq!(t.hp(B), 40);
        }
        "Azor's Elocutors" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            assert_eq!(t.va(x), 1);
        }
        "Azor, the Lawbringer" => {
            let y = t.add(db, B, "Shock", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.phase(B, Step::Main1);
            assert!(!t.can(y));
        }
        "Ballroom Brawlers" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            t.group(&[x]);
            t.has(x, "FirstStrike");
            t.has(y, "FirstStrike");
        }
        "Bane, Lord of Darkness" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            assert_eq!(t.hand(A), 1);
        }
        "Barrow-Blade" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "White Knight", Battlefield);
            t.equip(x, y);
            t.group(&[y]);
            t.block(z, y);
            assert!(!t.kw(z, "FirstStrike"));
        }
        "Bartz and Boko" => {
            let y = t.add(db, A, "Storm Crow", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.g.obj(z).damage, 1);
        }
        "Battle Angels of Tyr" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Bonesplitter", Hand);
            t.hit(x);
            assert_eq!(t.hand(A), 1);
        }
        "Battlefield Scavenger" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            t.group(&[x]);
            t.check(t.last(y), Graveyard);
            assert_eq!(t.hand(A), 1);
        }
        "Battlemage's Bracers" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Prodigal Sorcerer", Battlefield);
            t.equip(x, y);
            let ac=t.legal(y).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets.iter().flatten().any(|&v|v==P(B)))).unwrap();
            t.run(ac);
            assert_eq!(t.hp(B), 38);
        }
        "Bell Borca, Spectral Sergeant" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            t.up();
            t.check(t.last(y), Exile);
            t.next();
        }
        "Bellowsbreath Ogre" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            assert_eq!(t.hp(B), 39);
        }
        "Benalish Commander" => {
            let x = t.add(db, A, n, Hand);
            t.act(x);
            t.up();
            let q = t.tokens("Soldier", 1);
        }
        "Benthic Anomaly" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Eldrazi", 1);
        }
        "Betor, Kin to All" => {
            let x = t.add(db, A, n, Battlefield);
            let r = t.add(db, A, "Rumbling Baloth", Battlefield);
            let r = t.add(db, A, "Rumbling Baloth", Battlefield);
            t.end();
            assert_eq!(t.hand(A), 1);
        }
        "Beza, the Bounding Spring" => {
            let y = t.add(db, B, "Bonesplitter", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hand(A), 1);
        }
        "Bill Ferny, Bree Swindler" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            t.block(z, x);
            let q = t.tokens("Treasure", 1);
        }
        "Biorganic Carapace" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.pow(y), 4);
            t.hit(y);
            assert_eq!(t.hand(A), 1);
        }
        "Biting-Palm Ninja" => {
            let z = t.add(db, B, "Runeclaw Bear", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.next();
            t.hit(x);
            t.check(t.last(z), Exile);
        }
        "Blade of the Bloodchief" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.equip(x, y);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(z));
            assert_eq!(t.va(y), 1);
        }
        "Bleeding Effect" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Wind Drake", Graveyard);
            let m = t.add(db, A, "Memnite", Battlefield);
            t.phase(A, Step::BeginCombat);
            t.has(m, "Flying");
        }
        "Blood Hypnotist" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Voldaren Epicure", Hand);
            t.cast(y);
            let q = t.tokens("Blood", 1);
            let u = q[0];
            let m = t.add(db, A, "Memnite", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let v = t.add(db, A, "Forest", Hand);
            t.aim = O(z);
            t.act(u);
            t.group(&[m]);
            assert!(!t.blocks(m, z));
        }
        "Blood Tyrant" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            assert_eq!(t.hp(A), 39);
            assert_eq!(t.hp(B), 39);
            if four {
                assert_eq!((t.hp(c), t.hp(d)), (39, 39));
                assert_eq!(t.va(x), 4);
            } else {
                assert_eq!(t.va(x), 2);
            }
        }
        "Bloodcrazed Hoplite" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Giant Growth", Hand);
            t.spell(q, O(x));
            assert_eq!(t.va(x), 1);
        }
        "Bloodlord of Vaasgoth" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            let y = t.add(db, A, "Vampire Nighthawk", Hand);
            t.cast(y);
            let u = t.find(A, "Vampire Nighthawk");
            assert_eq!(t.va(u), 3);
        }
        "Bloodroot Apothecary" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Treasure", 1);
            assert!(t.all_tokens(B).len() == 1);
        }
        "Boltbender" => {
            let x = t.add(db, A, n, Hand);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let x = t.mask(x);
            let u = t.add(db, A, SH, Hand);
            t.submit(Action::cast(u, vec![O(y)]));
            t.aim = O(z);
            t.act(x);
            assert_eq!(t.g.obj(z).damage, 2);
        }
        "Bone Dancer" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Runeclaw Bear", Graveyard);
            t.hit(x);
            t.check(t.last(z), Battlefield);
            assert_eq!(t.g.obj(t.last(z)).controller, A);
            assert_eq!(t.hp(B), 40);
        }
        "Booby Trap" => {
            let y = t.add(db, B, "Runeclaw Bear", Library);
            t.prefer = "Runeclaw Bear";
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.phase(B, Step::Main1);
            t.check(t.last(x), Graveyard);
            assert_eq!(t.hp(B), 30);
        }
        "Borg Cube" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Exile);
        }
        "Borg Queen, Perfection Manifest" => {
            let z = t.add(db, B, "Runeclaw Bear", Graveyard);
            t.aim = O(z);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Battlefield);
            assert_eq!(t.g.obj(t.last(z)).controller, A);
        }
        "Bounty of the Luxa" => {
            let x = t.add(db, A, n, Battlefield);
            t.next();
            assert_eq!(t.va(x), 1);
            assert_eq!(t.hand(A), 2);
        }
        "Brad Boimler, Eager Ensign" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            let y = t.add(db, A, "Battlegrowth", Hand);
            t.spell(y, O(x));
            assert_eq!(t.va(x), 2);
        }
        "Braids, Arisen Nightmare" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.prefer = "Runeclaw Bear";
            t.end();
            t.check(t.last(y), Graveyard);
        }
        "Brambleguard Veteran" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Rumbling Baloth", Hand);
            t.free(q);
            t.has(x, "Vigilance");
        }
        "Breena, the Demagogue" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            t.group(&[y]);
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.va(x), 2);
        }
        "Brenard, Ginger Sculptor" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            t.check(t.last(y), Exile);
            let q = t.tokens("Golem", 1);
        }
        "Brimaz, Blight of Oreskos" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Myr Enforcer", Hand);
            t.cast(y);
            let q = t.tokens("Incubator", 1);
        }
        "Brimaz, King of Oreskos" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            let q = t.tokens("Cat", 1);
        }
        "Brimstone Vandal" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.up();
            assert_eq!(t.hp(B), 39);
        }
        "Bruna, Light of Alabaster" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Holy Strength", Hand);
            t.group(&[x]);
            t.check(t.last(y), Battlefield);
        }
        "Bruse Tarl, Roving Rancher" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Ox", 1);
        }
        "Bumi, Unleashed" => {
            let f = t.add(db, A, "Forest", Battlefield);
            t.aim = O(f);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(f), 4);
            assert!(t.g.is_creature(f));
        }
        "Buzzard-Wasp Colony" => {
            let m = t.add(db, A, "Memnite", Battlefield);
            t.prefer = "Memnite";
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(m), Graveyard);
            assert_eq!(t.hand(A), 1);
        }
        "Cait, Cage Brawler" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            assert_eq!(t.va(x), 2);
        }
        "Calamity, Galloping Inferno" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.act(x);
            t.group(&[x]);
            assert_eq!(t.all_tokens(A).len(), 2);
        }
        "Call the Spirit Dragons" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Shivan Dragon", Battlefield);
            t.up();
            assert_eq!(t.va(y), 1);
        }
        "Call to Arms" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(x), Graveyard);
        }
        "Canoptek Wraith" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            t.check(t.last(x), Graveyard);
            assert_eq!(t.lib(A), 28);
        }
        "Canyon Vaulter" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Renegade Freighter", Battlefield);
            t.act(y);
            t.has(y, "Flying");
        }
        "Caparocti Sunborn" => {
            let x = t.add(db, A, n, Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            let a = t.add(db, A, "Bonesplitter", Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            t.group(&[x]);
            t.tap(m, true);
            t.tap(a, true);
            t.check(t.last(y), Battlefield);
        }
        "Capricious Efreet" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            t.check(t.last(x), Graveyard);
        }
        "Captain America, Team Leader" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Spider-Man, Web-Slinger", Hand);
            t.cast(y);
            assert_eq!(t.va(x), 1);
        }
        "Captain Rex Nebula" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            t.phase(A, Step::BeginCombat);
            assert!(t.kind(y, "Vehicle"));
        }
        "Captivating Glance" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            t.end();
            assert_eq!(t.g.obj(t.last(y)).controller, B);
        }
        "Caradora, Heart of Alacria" => {
            let y = t.add(db, A, "Renegade Freighter", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Hand);
        }
        "Carrion Rats" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            t.hit(x);
            t.check(t.last(y), Exile);
            assert_eq!(t.hp(B), 40);
        }
        "Carrion Wurm" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            let u = t.add(db, A, "Memnite", Graveyard);
            let v = t.add(db, A, "Wind Drake", Graveyard);
            t.hit(x);
            t.check(t.last(y), Exile);
            assert_eq!(t.hp(B), 40);
        }
        "Cass, Hand of Vengeance" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let a = t.add(db, A, "Short Sword", Battlefield);
            t.equip(a, y);
            t.all = true;
            t.aim = O(x);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            assert_eq!(t.g.obj(a).attached_to, Some(x));
        }
        "Catharsis" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Kithkin", 2);
        }
        "Caves of Chaos Adventurer" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            t.hit(x);
            t.check(t.last(y), Exile);
            assert!(t.can(t.last(y)));
        }
        "Celestial Convergence" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(x), 7);
            t.up();
            assert_eq!(t.va(x), 6);
        }
        "Celestus Sanctifier" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.up();
            assert!(t.amount(A, Graveyard) > 0);
        }
        "Centaur of Attention" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::DiceRolled { .. })));
        }
        "Cephalid Facetaker" => {
            let x = t.add(db, A, n, Battlefield);
            let d = t.add(db, A, "Wind Drake", Battlefield);
            t.aim = O(d);
            t.phase(A, Step::BeginCombat);
            t.has(x, "Flying");
        }
        "Champions from Beyond" => {
            let x = t.add(db, A, n, Hand);
            let mut a = Action::cast(x, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.x = 2
            };
            t.run(a);
            let x = t.last(x);
            let q = t.tokens("Hero", 2);
        }
        "Champions of Minas Tirith" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::BecameMonarch { .. })));
        }
        "Champions of Tyr" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.cast(q);
            let b = t.last(q);
            assert_eq!(t.va(b), 1);
        }
        "Chance Encounter" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Krark's Thumb", Battlefield);
            let u = t.add(db, A, "Mana Clash", Hand);
            t.spell(u, P(B));
            assert!(t.va(x) > 0);
        }
        "Chancellor of the Annex" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Shock", Hand);
            t.phase(B, Step::Main1);
            t.yes = false;
            t.spell(y, P(A));
            assert_eq!(t.hp(A), 40);
            t.check(t.last(y), Graveyard);
        }
        "Chaos Balor" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            t.group(&[x]);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::Discarded { .. })));
        }
        "Chaos Dragon" => {
            let x = t.add(db, A, n, Battlefield);
            t.phase(A, Step::BeginCombat);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::DiceRolled { .. })));
        }
        "Chaos Moon" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Raging Goblin", Battlefield);
            t.up();
            assert_eq!(t.pow(y), 2);
        }
        "Chira, All In" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Pixie Guide", Hand);
            t.cast(y);
            let u = t.add(db, A, "Contact Other Plane", Hand);
            t.cast(u);
            assert_eq!(t.va(x), 1);
            let q = t.tokens("Treasure", 1);
        }
        "Chittering Skullspeaker" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hp(A), 39);
            assert_eq!(t.hand(A), 1);
        }
        "Claim the Kingdom" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let f = t.add(db, A, "Forest", Hand);
            t.aim = O(y);
            t.land(f);
            assert_eq!(t.va(x), 1);
            assert_eq!(t.va(y), 1);
        }
        "Clone Shell" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.lib(A), 29);
        }
        "Cockatrice" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Air Elemental", Battlefield);
            t.group(&[x]);
            t.block(z, x);
            t.phase(A, Step::Main2);
            t.check(t.last(z), Graveyard);
        }
        "Combat Calligrapher" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            let q = t.tokens("Inkling", 1);
        }
        "Commander Liara Portyr" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            t.group(&[x]);
            t.check(t.last(y), Exile);
            t.phase(A, Step::Main2);
            assert!(t.can(t.last(y)));
        }
        "Communal Brewing" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(x), 2);
            assert_eq!(t.hand(B), 1);
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.cast(q);
            let b = t.last(q);
            assert_eq!(t.va(b), 2);
        }
        "Component Collector" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.aim = O(y);
            if four {
                t.phase(c, Step::Main1);
            } else {
                t.up();
            }
            t.tap(y, true);
        }
        "Conclave Mentor" => {
            let x = t.add(db, A, n, Battlefield);
            let baseline = t.pow(x);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert!(t.hp(A) == 40 + baseline);
        }
        "Confusion in the Ranks" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.cast(q);
            let b = t.last(q);
            assert_eq!(t.g.obj(t.last(b)).controller, B);
            assert_eq!(t.g.obj(t.last(z)).controller, A);
        }
        "Construct a Cosmic Cube" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Divination", Hand);
            t.free(q);
            let q = t.tokens("Villain", 1);
            assert_eq!(t.va(x), 1);
        }
        "Consuming Ferocity" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            t.up();
            assert_eq!(t.va(y), 1);
        }
        "Contamination" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            t.check(t.last(x), Graveyard);
        }
        "Corpseberry Cultivator" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            let u = t.add(db, A, "Rumbling Baloth", Graveyard);
            let v = t.add(db, A, "Memnite", Graveyard);
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.va(x), 1);
        }
        "Corrosion" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Memnite", Battlefield);
            t.up();
            t.check(t.last(z), Graveyard);
        }
        "Corrosive Ooze" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let a = t.add(db, B, "Bonesplitter", Battlefield);
            t.phase(B, Step::Main1);
            t.equip(a, z);
            t.next();
            t.group(&[x]);
            t.block(z, x);
            t.phase(A, Step::Main2);
            t.check(t.last(a), Graveyard);
        }
        "Court of Ambition" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::BecameMonarch { .. })));
            t.up();
            assert_eq!(t.hp(B), 34);
        }
        "Court of Cunning" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::BecameMonarch { .. })));
            t.up();
            assert_eq!(t.lib(B), 19);
        }
        "Court of Locthwain" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::BecameMonarch { .. })));
            t.up();
            assert_eq!(t.lib(B), 28);
        }
        "Court of Vantress" => {
            let m = t.add(db, A, "Memnite", Battlefield);
            t.aim = O(m);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::BecameMonarch { .. })));
            t.up();
            assert_eq!(t.all_tokens(A).len(), 1);
        }
        "Crackdown Construct" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Mind Stone", Battlefield);
            let baseline = t.pow(x);
            t.act(y);
            assert_eq!(t.pow(x), baseline + 1);
        }
        "Crashing Boars" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            assert!(t
                .g
                .clone()
                .submit(B, Action::DeclareBlockers { blocks: vec![] })
                .is_err());
            assert!(t.blocks(x, z));
        }
        "Creeping Dread" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Forest", Hand);
            t.up();
            t.check(t.last(y), Graveyard);
            assert_eq!(t.hp(B), 37);
        }
        "Crimestopper Sprite" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.tap(z, true);
        }
        "Crucias, Titan of the Waves" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            t.end();
            t.check(t.last(y), Graveyard);
            let q = t.tokens("Treasure", 1);
        }
        "Cult of Skaro" => {
            let x = t.add(db, A, n, Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            t.group(&[x]);
            assert!(t.va(m) == 1 || t.hand(A) == 2 || t.all_tokens(A).len() == 1 || t.hp(B) == 36);
        }
        "Curator of Sun's Creation" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let u = t.add(db, A, "Memnite", Library);
            let v = t.add(db, A, "Geological Appraiser", Hand);
            t.cast(v);
            t.check(t.last(y), Battlefield);
            t.check(t.last(u), Battlefield);
        }
        "Curse of Bounty" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, P(B));
            let x = t.last(q);
            t.group(&[y]);
            t.tap(y, false);
        }
        "Curse of Disturbance" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, P(B));
            let x = t.last(q);
            t.group(&[y]);
            let q = t.tokens("Zombie", 1);
        }
        "Curse of Inertia" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, P(B));
            let x = t.last(q);
            t.aim = O(z);
            t.group(&[y]);
            t.tap(z, true);
        }
        "Curse of Opulence" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, P(B));
            let x = t.last(q);
            t.group(&[y]);
            let q = t.tokens("Gold", 1);
        }
        "Curse of Vengeance" => {
            let q = t.add(db, A, n, Hand);
            t.spell(q, P(A));
            let x = t.last(q);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.va(x), 1);
        }
        "Círdan the Shipwright" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            if four {
                assert_eq!(t.hand(A) + t.hand(B) + t.hand(c) + t.hand(d), 4);
            } else {
                assert!(t.hand(A) + t.hand(B) == 2);
            }
        }
        "Damocles Base, Sword of Kang" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let r = t.add(db, A, "Rumbling Baloth", Battlefield);
            t.act(x);
            t.hit(x);
            t.check(t.last(z), Graveyard);
        }
        "Daredevil Dragster" => {
            let x = t.add(db, A, n, Battlefield);
            let r = t.add(db, A, "Rumbling Baloth", Battlefield);
            t.act(x);
            t.hit(x);
            assert_eq!(t.va(x), 1);
        }
        "Darigaaz Reincarnated" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            t.check(t.last(x), Exile);
            t.up();
            assert!(t.va(t.last(x)) == 2);
        }
        "Darigaaz, Shivan Champion" => {
            let x = t.add(db, A, n, Battlefield);
            t.end();
            assert!(t.amount(A, Exile) == 1);
        }
        "Dark Leo & Shredder" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            let q = t.tokens("Ninja", 1);
        }
        "Darksteel Hydra" => {
            let x = t.add(db, A, n, Hand);
            let mut a = Action::cast(x, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.x = 2
            };
            t.run(a);
            let x = t.last(x);
            t.held(A, "Darksteel Ingot");
            t.held(A, "Darksteel Plate");
        }
        "Davros, Dalek Creator" => {
            let x = t.add(db, A, n, Battlefield);
            let v = t.add(db, A, "Lightning Bolt", Hand);
            t.spell(v, P(B));
            t.end();
            let q = t.tokens("Dalek", 1);
        }
        "Dawn of a New Age" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.end();
            assert_eq!(t.hand(A), 1);
            t.check(t.last(x), Graveyard);
            assert_eq!(t.hp(A), 44);
        }
        "Death Is Irrelevant" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            t.end();
            t.check(t.last(y), Battlefield);
        }
        "Death to Our Enemies" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.va(x), 1);
            let q = t.tokens("Treasure", 1);
        }
        "Deathgazer" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            t.block(z, x);
            t.phase(A, Step::Main2);
            t.check(t.last(z), Graveyard);
        }
        "Deceit" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Hand);
        }
        "Defiant Greatmaw" => {
            let r = t.add(db, A, "Rumbling Baloth", Battlefield);
            t.aim = O(r);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(r), 2);
            t.pt(r, 2, 2);
        }
        "Defiler of Dreams" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Wind Drake", Hand);
            t.free(q);
            assert_eq!(t.hand(A), 1);
        }
        "Defiler of Faith" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Elite Vanguard", Hand);
            t.free(q);
            let q = t.tokens("Soldier", 1);
        }
        "Defiler of Flesh" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, "Walking Corpse", Hand);
            t.free(q);
            assert_eq!(t.pow(y), 3);
            t.has(y, "Menace");
        }
        "Defiler of Instinct" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Raging Goblin", Hand);
            t.cast(y);
            assert_eq!(t.hp(B), 39);
        }
        "Defiler of Vigor" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.free(q);
            assert_eq!(t.va(y), 1);
        }
        "Delaying Shield" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(A));
            assert_eq!(t.va(x), 2);
            t.up();
            assert_eq!(t.va(x), 0);
        }
        "Delina, Wild Mage" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            t.yes = false;
            t.group(&[x]);
            assert_eq!(t.all_tokens(A).len(), 1);
        }
        "Demonic Covenant" => {
            let x = t.add(db, A, n, Battlefield);
            t.end();
            let q = t.tokens("Demon", 1);
            assert_eq!(t.lib(A), 28);
        }
        "Descendants' Path" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let u = t.add(db, A, "Runeclaw Bear", Library);
            t.up();
            t.check(t.last(u), Battlefield);
        }
        "Descent into Madness" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            assert!(t.amount(A, Exile) > 0);
        }
        "Desert Were-Worm" => {
            let x = t.add(db, A, n, Battlefield);
            let r = t.add(db, A, "Rumbling Baloth", Battlefield);
            let y = t.add(db, A, "Rumbling Baloth", Battlefield);
            let u = t.add(db, A, "Rumbling Baloth", Battlefield);
            t.group(&[y, u, r]);
            t.tap(y, false);
            t.tap(r, false);
        }
        "Desolation Angel" => {
            let f = t.add(db, A, "Forest", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(f), Graveyard);
        }
        "Desolation Giant" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Graveyard);
            t.check(t.last(z), Battlefield);
        }
        "Detritivore" => {
            let x = t.add(db, A, n, Hand);
            let z = t.add(db, B, "City of Brass", Battlefield);
            t.act(x);
            t.up();
            t.check(t.last(z), Graveyard);
        }
        "Disciple of Perdition" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.hp(A), 39);
        }
        "Divine Intervention" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(x), 2);
            t.up();
            assert_eq!(t.va(x), 1);
        }
        "Doctor Octopus, Master Planner" => {
            let x = t.add(db, A, n, Battlefield);
            t.end();
            assert_eq!(t.hand(A), 8);
        }
        "Doctor Strange, Surgeon" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let u = t.add(db, A, "Feed the Clan", Hand);
            t.cast(u);
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.pow(y), 4);
            t.has(y, "Vigilance");
        }
        "Done for the Day" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Universal Automaton", Battlefield);
            t.end();
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 1);
        }
        "Doom Reigns Supreme" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Universal Automaton", Hand);
            t.cast(y);
            assert_eq!(t.va(x), 1);
            assert_eq!(t.hp(B), 39);
        }
        "Doors of Durin" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let u = t.add(db, A, "Runeclaw Bear", Library);
            t.group(&[y]);
            t.check(t.last(u), Battlefield);
        }
        "Dr. Eggman" => {
            let x = t.add(db, A, n, Battlefield);
            t.end();
            assert_eq!(t.hand(A), 1);
        }
        "Dr. Leonard \"Bones\" McCoy" => {
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Hand);
        }
        "Dr. McCoy, Surly Surgeon" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(y), 1);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            t.check(t.last(y), Battlefield);
            assert_eq!(t.va(y), 0);
        }
        "Draconian Gate-Bot" => {
            t.g.seat
                .attraction_decks
                .insert(A, vec![db.get("Trial Attraction").unwrap()]);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let y = t.find(A, "Trial Attraction");
        }
        "Dragon Turtle" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.tap(z, true);
            t.tap(x, true);
            t.phase(B, Step::Main1);
            t.tap(z, true);
        }
        "Dragonfly Pilot" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.held(A, "Dragonfly Suit");
        }
        "Dread Specter" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            t.block(z, x);
            t.phase(A, Step::Main2);
            t.check(t.last(z), Graveyard);
        }
        "Dread Wight" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Wall of Stone", Battlefield);
            t.group(&[x]);
            t.block(z, x);
            t.phase(A, Step::Main2);
            assert_eq!(t.va(z), 1);
        }
        "Dream Devourer" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            let baseline = t.pow(x);
            t.act(y);
            assert_eq!(t.pow(x), baseline + 2);
        }
        "Dream Fighter" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            t.block(z, x);
            assert!(!t.g.battlefield.contains(&z));
        }
        "Dream Tides" => {
            let x = t.add(db, A, n, Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            t.group(&[m]);
            t.tap(m, true);
            t.up();
            t.tap(m, false);
        }
        "Drover of the Swine" => {
            let y = t.add(db, A, "Bristling Boar", Graveyard);
            t.count = Some(1);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Battlefield);
        }
        "Dunbarrow Revivalist" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.free(q);
            let q = t.tokens("Role", 1);
        }
        "Duplicity" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.lib(A), 25);
        }
        "Dwarven Vigilantes" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            t.hit(x);
            assert_eq!(t.hp(B), 40);
            assert!(t.g.obj(z).damage > 0);
        }
        "Edgar, King of Figaro" => {
            let m = t.add(db, A, "Memnite", Battlefield);
            let a = t.add(db, A, "Bonesplitter", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.hand(A) >= 2);
        }
        "Elderscale Wurm" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hp(A), 7);
        }
        "Eldrazi Monument" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            t.check(t.last(x), Graveyard);
        }
        "Elenda and Azor" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Divination", Hand);
            t.free(q);
            t.end();
            let q = t.tokens("Vampire", 2);
            assert_eq!(t.hp(A), 36);
        }
        "Ellie, Brick Master" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            let q = t.tokens("Fungus", 1);
        }
        "Eluge, the Shoreless Sea" => {
            let f = t.add(db, A, "Forest", Battlefield);
            t.aim = O(f);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(f), 1);
            assert!(t.kind(f, "Island"));
        }
        "Embermouth Sentinel" => {
            let y = t.add(db, A, "Shivan Dragon", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.lib(A), 29);
        }
        "Emberwilde Djinn" => {
            let x = t.add(db, A, n, Battlefield);
            t.count = Some(1);
            t.phase(B, Step::Main1);
            assert_eq!(t.g.obj(t.last(x)).controller, B);
        }
        "Emptiness" => {
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Battlefield);
        }
        "Emrakul, the Aeons Torn" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.phase(A, Step::Upkeep);
            assert_eq!(t.lib(B), 30);
        }
        "Emrakul, the Promised End" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.phase(B, Step::Main1);
            assert!(t.g.seat.controlling.is_some());
        }
        "Enduring Bondwarden" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[x.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 2);
            t.g.refresh();
            t.aim = O(y);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert_eq!(t.va(y), 2);
        }
        "Engulfing Slagwurm" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            t.block(z, x);
            t.check(t.last(z), Graveyard);
            assert_eq!(t.hp(A), 44);
        }
        "Entangling Trap" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, A, "Lash Out", Hand);
            t.spell(y, O(z));
            t.tap(z, true);
        }
        "Eon Frolicker" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.phase(B, Step::Main1);
            t.phase(B, Step::End);
            t.phase(B, Step::Main1);
            assert_eq!(t.lib(A), 30);
        }
        "Equipoise" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.up();
            assert!(!t.g.battlefield.contains(&z));
        }
        "Erosion" => {
            let f = t.add(db, A, "Forest", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(f));
            let x = t.last(q);
            t.yes = false;
            t.up();
            t.check(t.last(f), Graveyard);
        }
        "Errant Minion" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            t.count = Some(0);
            t.up();
            assert_eq!(t.hp(A), 38);
        }
        "Ertha Jo, Frontier Mentor" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Mercenary", 1);
        }
        "Eshki, Temur's Roar" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Rumbling Baloth", Hand);
            t.free(q);
            assert_eq!(t.va(x), 1);
            assert_eq!(t.hand(A), 1);
        }
        "Essence Channeler" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Feed the Clan", Hand);
            t.cast(y);
            assert_eq!(t.va(x), 1);
        }
        "Etrata, Deadly Fugitive" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.lib(B), 29);
            assert_eq!(t.armed(A), 2);
        }
        "Etrata, the Silencer" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            t.hit(x);
            t.check(t.last(z), Exile);
        }
        "Euru, Acorn Scrounger" => {
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            let u = t.add(db, A, "Memnite", Graveyard);
            let v = t.add(db, A, "Rumbling Baloth", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
            t.check(t.last(u), Exile);
            t.check(t.last(v), Exile);
            assert!(format!("{:?}", t.events).contains("Foraged"));
        }
        "Everett K. Ross, Hapless Attaché" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let u = t.add(db, B, "Memnite", Battlefield);
            t.until(|g| g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.run(Action::DeclareAttackers {
                attackers: vec![(z, P(A)), (u, P(A))],
            });
            assert_eq!(t.hand(A), 1);
        }
        "Evidence Examiner" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Rumbling Baloth", Graveyard);
            t.phase(A, Step::BeginCombat);
            let q = t.tokens("Clue", 1);
        }
        "Exchange of Words" => {
            let d = t.add(db, A, "Wind Drake", Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(d);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.has(y, "Flying");
        }
        "Eye of Jace" => {
            let x = t.add(db, A, n, Battlefield);
            t.all = true;
            t.up();
            assert_eq!(t.lib(A), 29);
        }
        "Eye of the Storm" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Shock", Hand);
            t.spell(y, P(B));
            t.check(t.last(y), Exile);
        }
        "Ezio Auditore da Firenze" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            if four {
                t.until(|g| g.player(B).lost);
                assert!(!t.g.player(c).lost && !t.g.player(d).lost);
            } else {
                t.until(|g| matches!(g.pending(), Decision::GameOver { .. }));
            }
            assert!(t.g.player(B).lost);
        }
        "Ezuri, Stalker of Spheres" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[y.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 1);
            t.g.refresh();
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(y), 3);
        }
        "Far Fortune, End Boss" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.group(&[y]);
            assert_eq!(t.hp(B), 39);
        }
        "Faramir, Prince of Ithilien" => {
            let x = t.add(db, A, n, Battlefield);
            t.end();
            t.phase(B, Step::End);
            assert_eq!(t.hand(A), 1);
        }
        "Farrel's Mantle" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            t.aim = O(z);
            t.hit(y);
            t.check(t.last(z), Graveyard);
            assert_eq!(t.hp(B), 40);
        }
        "Farrel's Zealot" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            t.hit(x);
            assert_eq!(t.g.obj(z).damage, 3);
            assert_eq!(t.hp(B), 40);
        }
        "Fasting" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            assert_eq!(t.va(x), 1);
        }
        "Fateshaper Aspirant" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            t.count = Some(1);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(y), 1);
            t.has(y, "Indestructible");
        }
        "Fatespinner" => {
            let x = t.add(db, A, n, Battlefield);
            t.phase(B, Step::Main1);
            assert_eq!(t.hand(B), 0);
        }
        "Fblthp, Impossibly Lost" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.hit(y);
            assert_eq!(t.hand(A), 2);
            t.check(t.last(x), Library);
        }
        "Fear of Change" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
        }
        "Fear of Infinity" => {
            let x = t.add(db, A, n, Graveyard);
            let v = t.add(db, A, "Glorious Anthem", Hand);
            t.cast(v);
            t.check(t.last(x), Hand);
        }
        "Fear of Sleep Paralysis" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.tap(z, true);
            assert_eq!(t.va(z), 1);
        }
        "Fight or Flight" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, B, "Memnite", Battlefield);
            t.count = Some(1);
            t.phase(B, Step::BeginCombat);
            assert!(t.events.iter().any(|e| matches!(e, Event::Revealed { .. })));
        }
        "Firebender Ascension" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Soldier", 1);
        }
        "Firmament Sage" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.up();
            assert_eq!(t.hand(A), 1);
        }
        "Fishing Pole" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.equip(x, y);
            t.act(y);
            assert_eq!(t.va(x), 1);
            t.up();
            let q = t.tokens("Fish", 1);
        }
        "Flayer of Loyalties" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.g.obj(t.last(z)).controller, A);
            t.pt(z, 10, 10);
        }
        "Flockchaser Phantom" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            t.group(&[x]);
            t.phase(A, Step::Main2);
            let u = t.add(db, A, "Rumbling Baloth", Hand);
            let mut a = Action::cast(u, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.tap_to_pay = vec![y, m]
            };
            t.run(a);
            t.tap(y, true);
            t.tap(m, true);
        }
        "Floral Spuzzem" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Bonesplitter", Battlefield);
            t.hit(x);
            t.check(t.last(z), Graveyard);
            assert_eq!(t.hp(B), 40);
        }
        "Flourishing Defenses" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let u = t.add(db, A, "Scar", Hand);
            t.spell(u, O(y));
            let q = t.tokens("Elf", 1);
        }
        "Flubs, the Fool" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Hand);
            t.land(f);
            assert_eq!(t.hand(A), 1);
        }
        "Forge Boss" => {
            let m = t.add(db, A, "Memnite", Battlefield);
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Bloodthrone Vampire", Battlefield);
            t.act(y);
            assert_eq!(t.hp(B), 38);
        }
        "Forgehammer Centurion" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            assert_eq!(t.va(x), 1);
        }
        "Fraying Line" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(y), 1);
        }
        "Freyalise's Winds" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.group(&[y]);
            assert_eq!(t.va(y), 1);
        }
        "Frodo, Adventurous Hobbit" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Feed the Clan", Hand);
            t.cast(y);
            t.group(&[x]);
            assert!(format!("{:?}", t.events).contains("Ring"));
        }
        "Fungal Behemoth" => {
            let x = t.add(db, A, n, Hand);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.act(x);
            t.up();
            assert_eq!(t.va(y), 1);
        }
        "Fynn, the Fangbearer" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.g.player(B).counters.values().sum::<i32>(), 2);
        }
        "Galadriel, Elven-Queen" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Llanowar Elves", Hand);
            t.free(q);
            t.phase(A, Step::BeginCombat);
            assert!(t.hand(A) == 1 || t.va(x) > 0);
        }
        "Gale, Waterdeep Prodigy" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Divination", Graveyard);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.check(t.last(y), Exile);
            assert_eq!(t.hand(A), 2);
        }
        "Garland, Royal Kidnapper" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.g.monarch() == Some(B));
        }
        "Gavony Dawnguard" => {
            let y = t.add(db, A, "Wind Drake", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.up();
            t.check(t.last(y), Hand);
        }
        "Getaway Barrel" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let u = t.add(db, A, "Shatter", Hand);
            t.spell(u, O(x));
            t.check(t.last(y), Battlefield);
        }
        "Ghostly Keybearer" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Trial Hall", Battlefield);
            t.hit(x);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::DoorUnlocked { .. })));
        }
        "Giant Albatross" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Air Elemental", Battlefield);
            t.group(&[x]);
            t.block(z, x);
            t.phase(A, Step::Main2);
            assert!(t.hp(B) == 38 || t.last(z) != z);
        }
        "Gibbering Descent" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            t.phase(B, Step::Main1);
            t.check(t.last(y), Graveyard);
            assert_eq!(t.hp(B), 39);
        }
        "Gideon the Oathless" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            t.phase(B, Step::Main1);
            t.cast(y);
            assert_eq!(t.hp(B), 39);
        }
        "Gilded Ambusher" => {
            let x = t.add(db, A, n, Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            t.check(t.last(m), Graveyard);
            t.check(t.last(z), Exile);
        }
        "Gilded Drake" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.g.obj(t.last(x)).controller, B);
            assert_eq!(t.g.obj(t.last(z)).controller, A);
        }
        "Glamer Spinners" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let u = t.add(db, A, "Rumbling Baloth", Battlefield);
            let v = t.add(db, A, "Pacifism", Hand);
            t.spell(v, O(y));
            t.aim = O(y);
            t.prefer = "Rumbling Baloth";
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.g.obj(t.last(v)).attached_to == Some(u));
        }
        "Glava, Five-Advents Mage" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Stonecoil Serpent", Hand);
            t.cast_x(y, 1);
            let u = t.find(A, "Stonecoil Serpent");
            assert_eq!(t.va(u), 5);
        }
        "Glider Staff" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Exile);
        }
        "Glimmer Hoarder" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.hp(A), 39);
            assert_eq!(t.hand(A), 1);
        }
        "Glissa, Herald of Predation" => {
            let x = t.add(db, A, n, Battlefield);
            t.phase(A, Step::BeginCombat);
            let q = t.tokens("Incubator", 2);
        }
        "Glorfindel, Dauntless Rescuer" => {
            let x = t.add(db, A, n, Battlefield);
            let baseline = t.pow(x);
            let q = t.add(db, A, "Opt", Hand);
            t.free(q);
            assert_eq!(t.pow(x), baseline + 1);
        }
        "Glorious Purpose" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Raffine's Informant", Hand);
            t.cast(y);
            assert_eq!(t.va(x), 1);
        }
        "Glowing One" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.g.player(B).counters.values().sum::<i32>(), 4);
        }
        "Gluntch, the Bestower" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.end();
            assert!(t.va(y) == 2 || t.va(x) == 2 || t.hand(A) == 1 || t.hand(B) == 1);
        }
        "Goblin Airbrusher" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Roxi, Publicist to the Stars", Hand);
            t.cast(y);
            let q = t.tokens("Treasure", 2);
        }
        "Goblin Flotilla" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.yes = false;
            t.enemy(z);
            t.block(x, z);
            t.has(z, "FirstStrike");
        }
        "Goblin Morale Sergeant" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.group(&[x]);
            assert_eq!(t.lib(A), 31);
        }
        "Goblin Psychopath" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::CoinFlipped { .. })));
        }
        "Goblin Vandal" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Bonesplitter", Battlefield);
            t.hit(x);
            t.check(t.last(z), Graveyard);
            assert_eq!(t.hp(B), 40);
        }
        "God-Pharaoh's Gift" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            t.phase(A, Step::BeginCombat);
            t.check(t.last(y), Exile);
            let q = t.tokens("Zombie", 1);
        }
        "Godsend" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.equip(x, y);
            t.enemy(z);
            t.block(y, z);
            t.check(t.last(z), Exile);
        }
        "Gogo, Mysterious Mime" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.pow(y), 4);
            t.has(y, "Haste");
        }
        "Golbez, Crystal Collector" => {
            let x = t.add(db, A, n, Battlefield);
            t.all = true;
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            assert_eq!(t.lib(A), 29);
        }
        "Gollum, Riddle Master" => {
            let y = t.add(db, B, "Memnite", Hand);
            let z = t.add(db, B, "Elite Vanguard", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.phase(B, Step::Main1);
            t.cast(y);
            t.cast(z);
            assert_eq!(t.va(x), 1);
        }
        "Gollum, Scheming Guide" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            t.group(&[x]);
            assert!(t.events.iter().any(|e| matches!(e, Event::Revealed { .. })));
        }
        "Gonti, Night Minister" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.hit(y);
            assert_eq!(t.lib(B), 29);
        }
        "Gorex, the Tombshell" => {
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            let x = t.add(db, A, n, Hand);
            let mut c = mtg_engine::decision::Choices::default();
            c.x = 1;
            c.optional_costs = vec![0];
            c.cost_picks = vec![vec![y]];
            t.run(Action::Cast {
                card: x,
                choices: c,
            });
            t.check(t.last(y), Exile);
            t.next();
            t.hit(t.last(x));
            t.check(t.last(y), Hand);
        }
        "Gorgon Recluse" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            t.block(z, x);
            t.phase(A, Step::Main2);
            t.check(t.last(z), Graveyard);
        }
        "Gornog, the Red Reaper" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            assert!(t.kind(z, "Coward"));
        }
        "Graven Archfiend" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let x = t.add(db, A, n, Hand);
            let u = t
                .legal(x)
                .into_iter()
                .rev()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            t.run(u);
            let u = t.find(A, "Demonic Pact");
        }
        "Great Desert Hellion" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            t.up();
            t.check(t.last(y), Graveyard);
            t.check(t.last(x), Battlefield);
        }
        "Grell Philosopher" => {
            let z = t.add(db, B, "Sol Ring", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let v = t.last(x);
            t.next();
            t.mana(v);
            assert_eq!(t.g.player(A).pool.total(), 2);
        }
        "Grenzo, Crooked Jailer" => {
            let z = t.add(db, B, "Runeclaw Bear", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Exile);
        }
        "Grilka, Widowed Warrior" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.g.obj(t.last(z)).controller, A);
            t.has(z, "Haste");
        }
        "Grizzled Huntmaster" => {
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            let u = t.add(db, A, "Runeclaw Bear", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
        }
        "Grizzlegom, Hurloon Hero" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            let q = t.tokens("Soldier", 4);
            assert_eq!(t.hand(A), 4);
        }
        "Grothama, All-Devouring" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.group(&[y]);
            assert_eq!(t.g.obj(x).damage, 2);
        }
        "Gutmorn, Pactbound Servant" => {
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            let z = t.add(db, B, "Runeclaw Bear", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Graveyard);
            t.check(t.last(z), Graveyard);
        }
        "H.M.S. Bounty, Unlikely Timeship" => {
            let y = t.add(db, A, "Killer Whale", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Hand);
        }
        "Hag of Ceaseless Torment" => {
            let x = t.add(db, A, n, Battlefield);
            t.yes = false;
            t.up();
            assert_eq!(t.hp(B), 37);
        }
        "Hall of Gemstone" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Battlefield);
            t.up();
            t.mana(f);
            assert!(t.g.player(A).pool.count(Color::R.index()) == 1);
        }
        "Hammer Jammer" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::DiceRolled { .. })));
            assert!(t.va(x) > 0);
        }
        "Hand of the Praetors" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Glistener Elf", Hand);
            t.cast(y);
            assert_eq!(t.g.player(B).counters.values().sum::<i32>(), 1);
        }
        "Haphazard Bombardment" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(
                t.g.battlefield
                    .iter()
                    .filter(|&&i| t.g.obj(i).controller == B && t.va(i) == 1)
                    .count()
                    == 4
            );
        }
        "Happily Ever After" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hp(A), 45);
            assert_eq!(t.hp(B), 45);
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.hand(B), 1);
        }
        "Hardened Bonds" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let u = t.add(db, A, "Runeclaw Bear", Library);
            let v = t.add(db, A, "Battlegrowth", Hand);
            t.spell(v, O(y));
            t.check(t.last(u), Hand);
            assert!(!t.g.perpetual_effects_on(t.last(u)).is_empty());
        }
        "Harold and Bob, First Numens" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert_ne!(t.last(x), x);
            t.check(t.last(x), Battlefield);
        }
        "Harper Recruiter" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Prodigal Sorcerer", Library);
            t.group(&[x]);
            t.check(t.last(y), Hand);
        }
        "Harsh Mentor" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Mind Stone", Battlefield);
            t.phase(B, Step::Main1);
            t.act(z);
            assert_eq!(t.hp(B), 38);
        }
        "Haunting Wind" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Sol Ring", Battlefield);
            t.mana(y);
            assert_eq!(t.hp(A), 39);
        }
        "Hawkeye, Master Marksman" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.count = Some(2);
            t.group(&[x]);
            assert!(t.spell_mana() >= 2);
        }
        "Heartmender" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let u = t.add(db, A, "Scar", Hand);
            t.spell(u, O(y));
            assert_eq!(t.va(y), 1);
            t.up();
            assert_eq!(t.va(y), 0);
        }
        "Hellkite Charger" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            t.tap(x, false);
        }
        "Henry Wu, InGen Geneticist" => {
            let x = t.add(db, A, n, Battlefield);
            let r = t.add(db, A, "Rumbling Baloth", Battlefield);
            t.prefer = "Rumbling Baloth";
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(r), Graveyard);
            assert!(t.all_tokens(A).len() > 0);
        }
        "Herald of Anafenza" => {
            let x = t.add(db, A, n, Battlefield);
            t.act(x);
            let q = t.tokens("Warrior", 1);
        }
        "Herald of Leshrac" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            assert!(t
                .g
                .battlefield
                .iter()
                .any(|&i| t.g.obj(i).owner == B && t.g.obj(i).controller == A));
        }
        "Hero of Bretagard" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, A, "Swords to Plowshares", Hand);
            t.spell(y, O(z));
            assert_eq!(t.va(x), 1);
        }
        "Hex, Kellan's Companion" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Adventuring Fae", Hand);
            let u = t
                .legal(y)
                .into_iter()
                .rev()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            t.run(u);
            t.check(t.last(x), Exile);
            assert!(t.g.perpetual_effects_on(t.last(x)).len() >= 1);
        }
        "High Marshal Arguel" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Arguel's Blood Fast", Battlefield);
            let v = t.add(db, A, "Temple of Aclazotz", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            let q = t.tokens("Vampire", 2);
        }
        "High Score" => {
            let x = t.add(db, A, n, Battlefield);
            let r = t.add(db, A, "Rumbling Baloth", Battlefield);
            t.end();
            assert_eq!(t.hand(A), 1);
        }
        "Highway Reaver" => {
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
        }
        "Holo-Engineer" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Illusion", 1);
        }
        "Homarid" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            assert_eq!(t.va(x), 1);
        }
        "Honest Work" => {
            let y = t.add(db, B, "Runeclaw Bear", Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[y.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 1);
            t.g.refresh();
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            t.tap(y, true);
            assert_eq!(t.va(y), 0);
        }
        "Horn of the Mark" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            let u = t.add(db, A, "Rumbling Baloth", Library);
            t.group(&[y, m]);
            t.check(t.last(u), Hand);
        }
        "Hulkling, Young Avenger" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.has(x, "Flying");
            assert!(t.kind(x, "Bear"));
        }
        "Human Torch" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.phase(A, Step::BeginCombat);
            t.has(x, "DoubleStrike");
        }
        "Hurkyl, Master Wizard" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Shock", Library);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.end();
            t.check(t.last(y), Hand);
        }
        "Ichormoon Gauntlet" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[y.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 1);
            t.g.refresh();
            t.aim = O(y);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.va(y), 2);
        }
        "Imprison" => {
            let y = t.add(db, A, "Prodigal Sorcerer", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            let ac=t.legal(y).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets.iter().flatten().any(|&v|v==P(B)))).unwrap();
            t.run(ac);
            assert_eq!(t.hp(B), 40);
        }
        "Impulsive Maneuvers" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.hit(y);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::CoinFlipped { .. })));
        }
        "Indominus Rex, Alpha" => {
            let y = t.add(db, A, "Wind Drake", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Graveyard);
            assert_eq!(t.va(x), 1);
            assert_eq!(t.hand(A), 1);
        }
        "Infernal Medusa" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.enemy(z);
            t.block(x, z);
            t.phase(B, Step::End);
            t.check(t.last(z), Graveyard);
        }
        "Infernal Phantom" => {
            let x = t.add(db, A, n, Battlefield);
            let baseline = t.pow(x);
            let y = t.add(db, A, "Pacifism", Hand);
            t.spell(y, O(x));
            assert_eq!(t.pow(x), baseline + 2);
        }
        "Infesting Radroach" => {
            let x = t.add(db, A, n, Battlefield);
            let baseline = t.pow(x);
            t.hit(x);
            assert!(t.g.player(B).counters.values().sum::<i32>() == baseline);
        }
        "Infinite Authority" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Wall of Wood", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            t.group(&[y]);
            t.block(z, y);
            t.phase(A, Step::Main2);
            t.check(t.last(z), Graveyard);
        }
        "Infinite Reflection" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let d = t.add(db, A, "Wind Drake", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(d));
            let x = t.last(q);
            t.has(y, "Flying");
        }
        "Inspirit, Flagship Vessel" => {
            let x = t.add(db, A, n, Battlefield);
            let r = t.add(db, A, "Rumbling Baloth", Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            t.act(x);
            t.aim = O(m);
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.va(m), 1);
        }
        "Iron Apprentice" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[x.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 2);
            t.g.refresh();
            t.aim = O(y);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert_eq!(t.va(y), 2);
        }
        "Iron Mastiff" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::DiceRolled { .. })));
        }
        "Isu the Abominable" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Snow-Covered Forest", Hand);
            t.land(f);
            assert_eq!(t.va(x), 1);
        }
        "Itazura, Lingering Wick" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            assert_eq!(t.lib(A), 27);
        }
        "Jandor, Fortuned Traveler" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Trained Arynx", Battlefield);
            let r = t.add(db, A, "Rumbling Baloth", Battlefield);
            t.act(y);
            t.group(&[y]);
            assert_eq!(t.hand(A), 1);
            let q = t.tokens("Food", 1);
        }
        "Jared Carthalion, True Heir" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::BecameMonarch { .. })));
        }
        "Jarsyl, Dark Age Scion" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Elite Vanguard", Graveyard);
            t.phase(A, Step::BeginCombat);
            t.check(t.last(y), Battlefield);
        }
        "Jaws, Relentless Predator" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert!(t.all_tokens(A).len() > 0);
        }
        "Jaya's Phoenix" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Jace Beleren", Battlefield);
            t.hit(x);
            t.act(y);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::AbilityCopied { .. })));
        }
        "Jeskai Infiltrator" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert!(t.armed(A) == 2);
            assert_eq!(t.lib(A), 29);
        }
        "Jiang Yanggu, Alone" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let u = t.add(db, A, "Runeclaw Bear", Hand);
            t.group(&[y]);
            t.check(t.last(u), Graveyard);
            assert_eq!(t.va(y), 1);
        }
        "Johan" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.group(&[y]);
            t.tap(y, false);
        }
        "Jon Irenicus, Shattered One" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            t.end();
            assert_eq!(t.g.obj(t.last(y)).controller, B);
            assert_eq!(t.va(y), 2);
            t.tap(y, true);
        }
        "Jukai Liberator" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.hand(A), 1);
        }
        "Jumbo Imp" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::DiceRolled { .. })));
            assert!(t.va(x) > 0);
        }
        "Kaalia, Zenith Seeker" => {
            let y = t.add(db, A, "Shivan Dragon", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Hand);
        }
        "Kai Winn, Faithless Leader" => {
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            t.prefer = "Runeclaw Bear";
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.phase(B, Step::Main1);
            t.cast(y);
            assert_eq!(t.hp(B), 37);
        }
        "Kalamax, the Stormsire" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.hp(B), 36);
        }
        "Kami of Transmutation" => {
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
        }
        "Kang, Suspicious Captain" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.until(|g| g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            assert!(t
                .g
                .clone()
                .submit(B, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
        }
        "Karlov Watchdog" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            let d = t.add(db, A, "Wind Drake", Battlefield);
            t.group(&[y, m, d]);
            assert_eq!(t.pow(y), 5);
        }
        "Karmic Justice" => {
            let x = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Bonesplitter", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, B, "Shatter", Hand);
            t.aim = O(z);
            t.phase(B, Step::Main1);
            t.spell(y, O(a));
            t.check(t.last(z), Graveyard);
        }
        "Karona's Zealot" => {
            let x = t.add(db, A, n, Hand);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            let x = t.flip(x);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, O(x));
            assert_eq!(t.g.obj(z).damage, 2);
        }
        "Karplusan Minotaur" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            assert!(t.hp(B) < 40 || t.hp(A) < 40);
        }
        "Katara, Seeking Revenge" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.events.iter().any(|e| matches!(e, Event::Drew { .. })));
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::Discarded { .. })));
        }
        "Kathril, Aspect Warper" => {
            let y = t.add(db, A, "Wind Drake", Graveyard);
            let m = t.add(db, A, "Memnite", Battlefield);
            t.aim = O(m);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.has(m, "Flying");
        }
        "Keen Duelist" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            t.up();
            assert_eq!(t.hp(B), 38);
        }
        "Keeper of Tresserhorn" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.hp(B), 38);
        }
        "Keeper of the Accord" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Battlefield);
            t.phase(B, Step::End);
            let q = t.tokens("Soldier", 1);
        }
        "Kefka, Dancing Mad" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Runeclaw Bear", Graveyard);
            t.end();
            t.check(t.last(z), Battlefield);
            assert_eq!(t.g.obj(t.last(z)).controller, A);
        }
        "Keral Keep Disciples" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Chandra Nalaar", Battlefield);
            t.act(y);
            assert_eq!(t.hp(B), 39);
        }
        "Ketramose, the New Dawn" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, A, "Swords to Plowshares", Hand);
            t.spell(y, O(z));
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.hp(A), 39);
        }
        "Kinetic Ooze" => {
            let x = t.add(db, A, n, Hand);
            let z = t.add(db, B, "Bonesplitter", Battlefield);
            t.aim = O(z);
            let mut a = Action::cast(x, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.x = 2
            };
            t.run(a);
            let x = t.last(x);
            t.check(t.last(z), Graveyard);
        }
        "Kiora, Sovereign of the Deep" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Sea Serpent", Hand);
            let u = t.add(db, A, "Runeclaw Bear", Library);
            t.cast(y);
            t.check(t.last(u), Battlefield);
        }
        "Kitnap" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            t.tap(y, true);
            assert_eq!(t.va(y), 3);
        }
        "Kobayashi Maru Scenario" => {
            let x = t.add(db, A, n, Battlefield);
            t.count = Some(1);
            t.up();
            assert_eq!(t.hand(A), 2);
        }
        "Kolodin, Triumph Caster" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Trained Arynx", Hand);
            t.cast(y);
            assert!(format!("{:?}", t.events).contains("Saddle"));
        }
        "Kozilek, the Broken Reality" => {
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            let z = t.add(db, B, "Rumbling Baloth", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hand(A), 2);
        }
        "Kukemssa Pirates" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Bonesplitter", Battlefield);
            t.hit(x);
            assert_eq!(t.g.obj(t.last(z)).controller, A);
        }
        "Kurkesh, Onakke Ancient" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Mind Stone", Battlefield);
            t.act(y);
            assert_eq!(t.hand(A), 2);
        }
        "Laccolith Grunt" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            t.group(&[x]);
            t.block(z, x);
            assert!(t.g.obj(z).damage > 0);
        }
        "Laccolith Rig" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            t.aim = O(z);
            t.group(&[y]);
            t.block(z, y);
            assert_eq!(t.g.obj(z).damage, 2);
        }
        "Laccolith Titan" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            t.group(&[x]);
            t.block(z, x);
            assert!(t.g.obj(z).damage > 0);
        }
        "Laccolith Warrior" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            t.group(&[x]);
            t.block(z, x);
            assert!(t.g.obj(z).damage > 0);
        }
        "Laccolith Whelp" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            t.group(&[x]);
            t.block(z, x);
            assert!(t.g.obj(z).damage > 0);
        }
        "Lady Loki, Agent of Chaos" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Shock", Hand);
            let u = t.add(db, A, "Runeclaw Bear", Library);
            t.spell(y, P(B));
            t.check(t.last(y), Exile);
            t.check(t.last(u), Battlefield);
        }
        "Lazav, Dimir Mastermind" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Wind Drake", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(z));
            t.has(x, "Flying");
        }
        "Leader, Super-Genius" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let u = t.add(db, A, "Rumbling Baloth", Hand);
            t.prefer = "Rumbling Baloth";
            t.aim = O(y);
            t.phase(A, Step::BeginCombat);
            t.check(t.last(u), Graveyard);
            assert_eq!(t.va(y), 1);
        }
        "Leori, Sparktouched Hunter" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Jace Beleren", Battlefield);
            t.prefer = "Jace";
            t.hit(x);
            t.act(y);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::AbilityCopied { .. })));
        }
        "Leyline Tyrant" => {
            let x = t.add(db, A, n, Battlefield);
            let o = t.add(db, A, "Mountain", Battlefield);
            let u = t.add(db, A, "Mountain", Battlefield);
            let v = t.add(db, A, "Mountain", Battlefield);
            t.mana(o);
            t.mana(u);
            t.mana(v);
            t.count = Some(2);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert_eq!(t.hp(B), 38);
            assert_eq!(t.g.player(A).pool.count(3), 0);
        }
        "Liberated Livestock" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            let q = t.tokens("Cat", 1);
            let q = t.tokens("Bird", 1);
            let q = t.tokens("Ox", 1);
        }
        "Lich" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(A));
            assert!(t.g.battlefield.len() == 28);
        }
        "Lich's Mastery" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Feed the Clan", Hand);
            t.cast(y);
            assert_eq!(t.hand(A), 5);
        }
        "Lily Bowen, Raging Grandma" => {
            let x = t.add(db, A, n, Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[x.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 2);
            t.g.refresh();
            t.up();
            assert_eq!(t.va(x), 4);
        }
        "Lim-Dûl's Cohort" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Drudge Skeletons", Battlefield);
            t.group(&[x]);
            t.block(z, x);
            t.submit(Action::Pass);
            t.act(z);
            t.phase(A, Step::Main2);
            t.check(t.last(z), Graveyard);
        }
        "Lim-Dûl's Hex" => {
            let x = t.add(db, A, n, Battlefield);
            t.count = Some(2);
            t.up();
            assert_eq!(t.hp(A), 39);
            assert_eq!(t.hp(B), 39);
        }
        "Lim-Dûl's Paladin" => {
            let mut side = t.clone();
            let a = side.add(db, A, n, Battlefield);
            let b = side.add(db, B, "Rumbling Baloth", Battlefield);
            side.attack(a);
            side.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            side.run(Action::DeclareBlockers {
                blocks: vec![(b, a)],
            });
            side.pt(a, 6, 6);
            let x = t.add(db, A, n, Battlefield);
            t.up();
            t.check(t.last(x), Graveyard);
            assert_eq!(t.hand(A), 1);
        }
        "Linvala, the Preserver" => {
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(A));
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hp(A), 43);
        }
        "Loki, God of Lies" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, O(z));
            assert_eq!(t.g.obj(t.last(z)).controller, A);
        }
        "Lorcan, Warlock Collector" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(z));
            t.check(t.last(z), Battlefield);
            assert_eq!(t.g.obj(t.last(z)).controller, A);
            assert_eq!(t.hp(A), 36);
        }
        "Luminate Primordial" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Exile);
            assert_eq!(t.hp(B), 44);
        }
        "Lurker in the Deep" => {
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Hand);
        }
        "Lurking Jackals" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.g.is_creature(x));
        }
        "Lux Artillery" => {
            let x = t.add(db, A, n, Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[m.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 30);
            t.g.refresh();
            t.end();
            assert_eq!(t.hp(B), 30);
        }
        "Magnanimous Magistrate" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            assert_eq!(t.va(x), 3);
        }
        "Magnetic Mountain" => {
            let x = t.add(db, A, n, Battlefield);
            let d = t.add(db, A, "Wind Drake", Battlefield);
            t.group(&[d]);
            t.up();
            t.tap(d, false);
        }
        "Mairsil, the Pretender" => {
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
        }
        "Majestic Myriarch" => {
            let x = t.add(db, A, n, Battlefield);
            let d = t.add(db, A, "Wind Drake", Battlefield);
            t.phase(A, Step::BeginCombat);
            t.has(x, "Flying");
        }
        "Make a _____ Splash" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(!t.g.stickers_on(x).is_empty());
        }
        "Mana Vortex" => {
            t.yes = false;
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(x), Graveyard);
        }
        "Mana-Charged Dragon" => {
            let x = t.add(db, A, n, Battlefield);
            let baseline = t.pow(x);
            t.count = Some(2);
            t.group(&[x]);
            assert!(t.pow(x) > baseline);
        }
        "Marcus, Mutant Mayor" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.hit(y);
            assert_eq!(t.va(y), 1);
        }
        "Mari, the Killing Quill" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(z));
            t.check(t.last(z), Exile);
        }
        "Marina Vendrell's Grimoire" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hand(A), 5);
        }
        "Marsh Viper" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.g.player(B).counters.values().sum::<i32>(), 2);
        }
        "Marvel Boy, Noh-Varr" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.free(q);
            assert_eq!(t.va(x), 1);
        }
        "Marvo, Deep Operative" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Rumbling Baloth", Library);
            t.group(&[x]);
            assert!(t.events.iter().any(|e| matches!(e, Event::Revealed { .. })));
        }
        "Master of Ceremonies" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            let q = t.tokens("Treasure", if four { 3 } else { 1 });
            if four {
                for opp in [B, c, d] {
                    let tokens = t.all_tokens(opp);
                    assert_eq!(tokens.len(), 1);
                    assert!(t.kind(tokens[0], "Treasure"));
                }
            }
        }
        "Master of Cruelties" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.hp(B), 1);
        }
        "Master of Predicaments" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            t.hit(x);
            t.check(t.last(y), Battlefield);
        }
        "Mathas, Fiend Seeker" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.end();
            assert_eq!(t.va(z), 1);
        }
        "Me, the Immortal" => {
            let x = t.add(db, A, n, Battlefield);
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.va(x), 1);
        }
        "Memory Vampire" => {
            let x = t.add(db, A, n, Battlefield);
            let baseline = t.pow(x);
            t.hit(x);
            assert_eq!(t.lib(B), 30 - baseline as usize);
        }
        "Mephidross Slime" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            t.check(t.last(x), Library);
            assert_eq!(t.lib(A), 32);
            assert!(t.g.perpetual_effects_on(t.last(x)).len() >= 1);
        }
        "Merfolk Tunnel-Guide" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let y = t.add(db, A, "Merfolk of the Pearl Trident", Hand);
            t.cast(y);
            assert_eq!(t.hand(A), 1);
        }
        "Michelangelo, Weirdness to 11" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Mutagen", 1);
        }
        "Midnight Crusader Shuttle" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let r = t.add(db, A, "Rumbling Baloth", Battlefield);
            t.act(x);
            t.group(&[x]);
            t.check(t.last(z), Graveyard);
        }
        "Mikey & Leo, Chaos & Order" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let u = t.add(db, A, "Battlegrowth", Hand);
            t.spell(u, O(y));
            assert_eq!(t.hand(A), 1);
        }
        "Mindbender Spores" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.enemy(z);
            t.block(x, z);
            assert_eq!(t.va(z), 4);
        }
        "Mindlink Mech" => {
            let x = t.add(db, A, n, Battlefield);
            let r = t.add(db, A, "Rumbling Baloth", Battlefield);
            t.act(x);
            assert!(t.kind(x, "Beast"));
        }
        "Minthara of the Absolute" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let baseline = t.pow(x);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            assert_eq!(t.pow(x), baseline + 1);
        }
        "Mirelurk Queen" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.g.player(B).counters.values().sum::<i32>(), 2);
        }
        "Mirri, Weatherlight Duelist" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, B, "Memnite", Battlefield);
            t.group(&[x]);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            assert!(t
                .g
                .clone()
                .submit(
                    B,
                    Action::DeclareBlockers {
                        blocks: vec![(z, x), (y, x)]
                    }
                )
                .is_err());
        }
        "Mishra, Eminent One" => {
            let x = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Bonesplitter", Battlefield);
            t.phase(A, Step::BeginCombat);
            let q = t.tokens("Construct", 1);
        }
        "Miss Highwater" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            t.hit(x);
            assert_eq!(t.hand(B), 7);
        }
        "Missy" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(z));
            assert_eq!(t.g.obj(t.last(z)).controller, A);
            t.check(t.last(z), Battlefield);
        }
        "Mister Negative" => {
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hp(A), 38);
            assert_eq!(t.hand(A), 2);
        }
        "Monk Gyatso" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Giant Growth", Hand);
            t.spell(q, O(y));
            t.check(t.last(y), Exile);
        }
        "Moonstone Harbinger" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Sengir Bats", Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(A));
            t.has(y, "Deathtouch");
        }
        "Mothlight Processionist" => {
            let x = t.add(db, A, n, Battlefield);
            let v = t.add(db, A, "Glorious Anthem", Hand);
            t.cast(v);
            t.held(A, n);
        }
        "Motion Sickness" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            t.tap(y, true);
        }
        "Motivated Pony" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.group(&[x, y]);
            assert_eq!(t.pow(y), 3);
        }
        "Mudslide" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.group(&[y]);
            t.up();
            t.tap(y, false);
        }
        "Muerra, Trash Tactician" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Universal Automaton", Battlefield);
            t.next();
            assert!(t.g.player(A).pool.total() > 0);
        }
        "Mutable Pupa" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Wind Drake", Hand);
            t.free(q);
            t.has(x, "Flying");
        }
        "Mutated Cultist" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[y.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 2);
            t.g.refresh();
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(y), 0);
        }
        "Myr Battlesphere" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Myr", 4);
        }
        "Márton Stromgald" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            t.group(&[x, y, m]);
            assert_eq!(t.pow(y), 4);
        }
        "Nantuko Slicer" => {
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            let z = t.add(db, B, "Rumbling Baloth", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.kick(q);
            let x = t.last(q);
            t.check(t.last(y), Hand);
        }
        "Narci, Fable Singer" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Seal of Fire", Battlefield);
            let ac=t.legal(y).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets.iter().flatten().any(|&v|v==P(B)))).unwrap();
            t.run(ac);
            assert_eq!(t.hand(A), 1);
        }
        "Nature's Wrath" => {
            let x = t.add(db, A, n, Battlefield);
            t.prefer = "Wind Drake";
            let q = t.add(db, A, "Wind Drake", Hand);
            t.cast(q);
            let d = t.last(q);
            t.check(t.last(d), Graveyard);
        }
        "Naya Soulbeast" => {
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(x), 2);
        }
        "Necra Sanctuary" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.up();
            assert_eq!(t.hp(B), 39);
        }
        "Necrodominance" => {
            let x = t.add(db, A, n, Battlefield);
            t.count = Some(2);
            t.end();
            assert_eq!(t.hp(A), 38);
            assert_eq!(t.hand(A), 2);
        }
        "Necromancy" => {
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Battlefield);
        }
        "Nefarious Lich" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Disenchant", Hand);
            t.submit(Action::cast(y, vec![O(x)]));
            if four {
                t.until(|g| g.player(A).lost);
                assert!(!t.g.player(c).lost && !t.g.player(d).lost);
            } else {
                t.until(|g| matches!(g.pending(), Decision::GameOver { .. }));
            }
            assert!(t.g.player(A).lost);
        }
        "Nephilim Epochal" => {
            let y = t.add(db, A, "Yore-Tiller Nephilim", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Hand);
        }
        "Netherese Puzzle-Ward" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::DiceRolled { .. })));
        }
        "New Perspectives" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hand(A), 3);
        }
        "Neyith of the Dire Hunt" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[y]);
            t.block(z, y);
            assert_eq!(t.hand(A), 1);
        }
        "Nightkin Ambusher" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.g.player(B).counters.values().sum::<i32>(), 4);
        }
        "Nihiloor" => {
            let y = t.add(db, A, "Rumbling Baloth", Battlefield);
            let z = t.add(db, B, "Memnite", Battlefield);
            t.prefer = "Rumbling Baloth";
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.tap(y, true);
            assert_eq!(t.g.obj(t.last(z)).controller, A);
        }
        "Nine-Fingers Keene" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Azorius Guildgate", Library);
            t.hit(x);
            t.check(t.last(y), Battlefield);
        }
        "Nine-Lives Familiar" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            t.end();
            t.check(t.last(x), Battlefield);
            assert!(t.va(t.last(x)) == 7);
        }
        "No Quarter" => {
            let x = t.add(db, A, n, Battlefield);
            let r = t.add(db, A, "Rumbling Baloth", Battlefield);
            let z = t.add(db, B, "Memnite", Battlefield);
            t.group(&[r]);
            t.block(z, r);
            t.check(t.last(z), Graveyard);
        }
        "Norn's Decree" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.enemy(z);
            t.phase(B, Step::End);
            assert_eq!(t.g.player(B).counters.values().sum::<i32>(), 1);
        }
        "Norn's Fetchling" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.held(A, "Plains");
        }
        "Nothic" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::DiceRolled { .. })));
        }
        "Nuka-Nuke Launcher" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let u = t.add(db, B, "Runeclaw Bear", Hand);
            t.equip(x, y);
            t.hit(y);
            t.phase(B, Step::Main1);
            t.cast(u);
            assert_eq!(t.g.player(B).counters.values().sum::<i32>(), 2);
        }
        "Oath of Druids" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            t.up();
            t.check(t.last(y), Battlefield);
        }
        "Oath of Ghouls" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            t.up();
            t.check(t.last(y), Hand);
        }
        "Oath of Lieges" => {
            let x = t.add(db, A, n, Battlefield);
            t.phase(B, Step::Main1);
            assert_eq!(t.lib(B), 28);
        }
        "Oath of Mages" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.phase(B, Step::Main1);
            assert_eq!(t.hp(A), 39);
        }
        "Oath of Scholars" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            t.up();
            assert_eq!(t.hand(A), 3);
        }
        "Obsessive Astronomer" => {
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.up();
            t.check(t.last(y), Graveyard);
            assert_eq!(t.hand(A), 1);
        }
        "Ocelot Pride" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Feed the Clan", Hand);
            t.cast(y);
            t.end();
            let q = t.tokens("Cat", 2);
        }
        "Ochre Jelly" => {
            let x = t.add(db, A, n, Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[x.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 2);
            t.g.refresh();
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            t.end();
            assert_eq!(t.all_tokens(A).len(), 1);
        }
        "Octavia, Living Thesis" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.pt(y, 8, 8);
        }
        "Octomancer" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Raise the Alarm", Hand);
            t.cast(y);
            t.end();
            let q = t.tokens("Soldier", 3);
        }
        "Odric, Lunarch Marshal" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let d = t.add(db, A, "Wind Drake", Battlefield);
            t.phase(A, Step::BeginCombat);
            t.has(y, "Flying");
        }
        "Oglor, Devoted Assistant" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            assert_eq!(t.lib(A), 29);
        }
        "Ogre Chitterlord" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Rat", 2);
        }
        "Ogre Geargrabber" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Bonesplitter", Battlefield);
            t.group(&[x]);
            assert_eq!(t.g.obj(t.last(z)).controller, A);
        }
        "Okaun, Eye of Chaos" => {
            let x = t.add(db, A, n, Battlefield);
            t.phase(A, Step::BeginCombat);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::CoinFlipped { .. })));
            let wins = t
                .events
                .iter()
                .filter(|e| matches!(e, Event::CoinFlipped { .. }))
                .count()
                - 1;
            assert_eq!(t.pow(x), 3 << wins);
        }
        "Olag and Miau, New Friends" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Savannah Lions", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, "Walking Corpse", Hand);
            t.free(q);
            assert_eq!(t.va(y), 1);
        }
        "Olinda the Oblivious" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(z), 1);
        }
        "Olivia, Crimson Bride" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            t.group(&[x]);
            t.check(t.last(y), Battlefield);
        }
        "Omnath, Locus of All" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Leatherback Baloth", Library);
            let u = t.add(db, A, "Runeclaw Bear", Library);
            t.next();
            t.check(t.last(y), Hand);
        }
        "Omnath, Locus of Creation" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hand(A), 1);
        }
        "Omnath, Locus of the Void" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Hand);
            t.land(f);
            assert_eq!(t.g.player(A).pool.total(), 2);
        }
        "Omnivorous Flytrap" => {
            let y = t.add(db, A, "Memnite", Graveyard);
            let u = t.add(db, A, "Forest", Graveyard);
            let v = t.add(db, A, "Shock", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(x), 2);
        }
        "Omo, Queen of Vesuva" => {
            let f = t.add(db, A, "Forest", Battlefield);
            t.aim = O(f);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(f), 1);
        }
        "Ophidian" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.hp(B), 40);
        }
        "Opulent Clomper" => {
            let x = t.add(db, A, n, Battlefield);
            let v = t.g.characteristics(x).colors.clone();
            t.up();
            assert!(t.g.characteristics(x).colors != v);
        }
        "Oracle of the Alpha" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.lib(A), 39);
        }
        "Oran-Rief Hydra" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Hand);
            t.land(f);
            assert_eq!(t.va(x), 2);
        }
        "Orcish Mine" => {
            let f = t.add(db, A, "Forest", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(f));
            let x = t.last(q);
            assert_eq!(t.va(x), 3);
            t.up();
            assert_eq!(t.va(x), 2);
        }
        "Orcish Squatters" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Forest", Battlefield);
            t.aim = O(z);
            t.hit(x);
            assert_eq!(t.g.obj(t.last(z)).controller, A);
            assert_eq!(t.hp(B), 40);
        }
        "Ordruun Mentor" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.group(&[y]);
            t.has(y, "FirstStrike");
        }
        "Orvar, the All-Form" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Giant Growth", Hand);
            t.spell(q, O(y));
            let q = t.tokens("Bear", 1);
        }
        "Orzhov Advokist" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.prefer = "Runeclaw Bear";
            t.up();
            assert_eq!(t.va(y), 2);
        }
        "Oubliette" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(!t.g.battlefield.contains(&y));
        }
        "Out of Time" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(x), 1);
        }
        "Out of the Tombs" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            assert_eq!(t.va(x), 2);
            assert_eq!(t.lib(A), 28);
        }
        "Outfitted Jouster" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let y = t.find(A, "Steelclaw Lance");
        }
        "Overflow Submatrix" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Memnite", Graveyard);
            t.free(y);
            t.check(t.last(y), Battlefield);
            assert!(t.va(t.last(y)) > 0);
        }
        "Overseer of Vault 76" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.free(q);
            assert_eq!(t.va(x), 1);
        }
        "Pako, Arcane Retriever" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            if four {
                assert_eq!(t.va(x), 4);
                assert_eq!((t.lib(c), t.lib(d)), (49, 49));
                for p in [A, B, c, d] {
                    assert_eq!(t.g.player(p).exile.len(), 1);
                }
            } else {
                assert_eq!(t.va(x), 2);
            }
            assert_eq!(t.lib(A), 29);
            assert_eq!(t.lib(B), 29);
        }
        "Parish-Blade Trainee" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[x.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 2);
            t.g.refresh();
            t.aim = O(y);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert_eq!(t.va(y), 2);
        }
        "Parker Luck" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let z = t.add(db, B, "Rumbling Baloth", Library);
            t.end();
            assert!(t.hp(A) < 40 || t.hp(B) < 40);
        }
        "Parnesse, the Subtle Brush" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Shock", Hand);
            t.phase(B, Step::Main1);
            t.yes = false;
            t.spell(y, P(A));
            assert_eq!(t.hp(A), 40);
        }
        "Peace in Our Time" => {
            let x = t.add(db, A, n, Battlefield);
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.va(x), 1);
            assert_eq!(t.hand(A), 1);
        }
        "Persuasive Interrogators" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Clue", 1);
        }
        "Pest Rescuer" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            let q = t.tokens("Pest", 1);
        }
        "Phabine, Boss's Confidant" => {
            let x = t.add(db, A, n, Battlefield);
            t.phase(A, Step::BeginCombat);
            if four {
                assert_eq!(t.all_tokens(A).len(), 4);
                for p in [A, B, c, d] {
                    assert_eq!(t.hand(p), 1);
                }
            } else {
                assert_eq!(t.all_tokens(A).len(), 2);
            }
        }
        "Phylactery Lich" => {
            let a = t.add(db, A, "Bonesplitter", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let y = t.add(db, A, "Shatter", Hand);
            t.spell(y, O(a));
            t.check(t.last(x), Graveyard);
        }
        "Pia's Revolution" => {
            let x = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Bonesplitter", Battlefield);
            let y = t.add(db, A, "Shatter", Hand);
            t.spell(y, O(a));
            assert!(t.hp(B) == 37 || t.hand(A) == 1);
        }
        "Political Triumph" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.free(q);
            assert_eq!(t.va(x), 1);
        }
        "Portal Mage" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.enemy(z);
            if four {
                for p in [B, c, d] {
                    assert_eq!(t.g.pending().player(), Some(p));
                    t.submit(Action::Pass);
                }
                assert_eq!(t.g.pending().player(), Some(A));
            } else {
                t.submit(Action::Pass);
                t.submit(Action::Pass);
            }
            t.aim = P(PlayerId(2));
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t
                .g
                .combat
                .as_ref()
                .unwrap()
                .attackers
                .contains(&(z, P(PlayerId(2)))));
        }
        "Portal Manipulator" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.enemy(z);
            if four {
                for p in [B, c, d] {
                    assert_eq!(t.g.pending().player(), Some(p));
                    t.submit(Action::Pass);
                }
                assert_eq!(t.g.pending().player(), Some(A));
            } else {
                t.submit(Action::Pass);
                t.submit(Action::Pass);
            }
            t.aim = P(PlayerId(2));
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t
                .g
                .combat
                .as_ref()
                .unwrap()
                .attackers
                .contains(&(z, P(PlayerId(2)))));
        }
        "Possibility Storm" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Rumbling Baloth", Library);
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.cast(q);
            let b = t.last(q);
            t.check(t.last(b), Library);
            t.check(t.last(y), Battlefield);
        }
        "Powerleech" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Mind Stone", Battlefield);
            t.phase(B, Step::Main1);
            t.act(z);
            assert_eq!(t.hp(A), 41);
        }
        "Predatory Sludge" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.prefer = "Rumbling Baloth";
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(z));
            t.held(A, n);
        }
        "Preferred Selection" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            t.check(t.last(x), Graveyard);
            assert_eq!(t.hand(A), 1);
        }
        "Preponderant Pearl" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.held(A, "Ponder");
        }
        "Priest of Possibility" => {
            let y = t.add(db, A, "Wind Drake", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.has(x, "Flying");
        }
        "Primeval Spawn" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert_eq!(t.lib(A), 20);
        }
        "Priority Boarding" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Contact Other Plane", Hand);
            t.cast(y);
            assert!(t.amount(A, Exile) == 1);
        }
        "Professor Hojo" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let a = t.add(db, A, "Bonesplitter", Battlefield);
            t.equip(a, y);
            assert_eq!(t.hand(A), 1);
        }
        "Protean Hydra" => {
            let x = t.add(db, A, n, Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[x.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 2);
            t.g.refresh();
            let y = t.add(db, A, "Scar", Hand);
            t.spell(y, O(x));
            t.end();
            assert_eq!(t.va(x), 3);
        }
        "Protean War Engine" => {
            let r = t.add(db, A, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.next();
            t.act(x);
            assert!(t.g.is_creature(x) && t.amount(A, Exile) > 0);
        }
        "Protector of the Crown" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::BecameMonarch { .. })));
        }
        "Psychic Battle" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert!(t.events.iter().any(|e| matches!(e, Event::Revealed { .. })));
        }
        "Puppet Raiser" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            let u = t.add(db, A, "Wind Drake", Library);
            t.end();
            t.check(t.last(y), Exile);
            t.check(t.last(u), Hand);
        }
        "Pygmy Hippo" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.hp(B), 40);
        }
        "Quantum Riddler" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hand(A), 2);
        }
        "Quest for Ula's Temple" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            t.up();
            assert_eq!(t.va(x), 1);
        }
        "Quickbeast Amulet" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.equip(x, y);
            let q = t.add(db, A, "Rumbling Baloth", Hand);
            t.free(q);
            assert_eq!(t.pow(y), 6);
        }
        "Quicksilver Fountain" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Battlefield);
            t.aim = O(f);
            t.up();
            assert_eq!(t.va(f), 1);
        }
        "Radiant Performer" => {
            let y = t.add(db, A, "Shock", Hand);
            t.submit(Action::cast(y, vec![P(B)]));
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hp(A), 38);
        }
        "Raggadragga, Goreguts Boss" => {
            let x = t.add(db, A, n, Battlefield);
            let l = t.add(db, A, "Llanowar Elves", Battlefield);
            t.group(&[l]);
            t.tap(l, false);
        }
        "Raging River" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            t.count = Some(1);
            t.group(&[m]);
            assert!(!t.blocks(m, z) || !t.blocks(m, y));
        }
        "Raka Sanctuary" => {
            let x = t.add(db, A, n, Battlefield);
            let v = t.add(db, A, "Elite Vanguard", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            t.up();
            assert_eq!(t.g.obj(z).damage, 1);
        }
        "Rankle and Torbran" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            let q = t.tokens("Treasure", 1);
        }
        "Ratadrabik of Urborg" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Isamaru, Hound of Konda", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            let q = t.tokens("Zombie", 1);
        }
        "Ravenloft Adventurer" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.lib(A), 29);
        }
        "Ravenous Gigantotherium" => {
            let z = t.add(db, B, "Memnite", Battlefield);
            t.aim = O(z);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Graveyard);
        }
        "Ravenous Rotbelly" => {
            let y = t.add(db, A, "Walking Corpse", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.prefer = "Walking Corpse";
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Graveyard);
            t.check(t.last(z), Graveyard);
        }
        "Rebellion of the Flamekin" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, A, "Lash Out", Hand);
            t.spell(y, O(z));
            let q = t.tokens("Elemental", 1);
        }
        "Reckless Velocitaur" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Renegade Freighter", Battlefield);
            t.act(y);
            t.has(y, "Trample");
        }
        "Redemptor Dreadnought" => {
            let x = t.add(db, A, n, Hand);
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            let u = t
                .legal(x)
                .into_iter()
                .rev()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            t.run(u);
            t.next();
            let u = t.find(A, n);
            let baseline = t.pow(u);
            t.group(&[u]);
            assert_eq!(t.pow(u), baseline + 2);
        }
        "Reflector Mage" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Hand);
        }
        "Regenerations Restored" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.up();
            assert_eq!(t.hp(A), 41);
        }
        "Reluctant Role Model" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.va(x), 1);
        }
        "Resolute Survivors" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Glory-Bound Initiate", Battlefield);
            t.group(&[y]);
            assert_eq!(t.hp(B), 39);
            assert_eq!(t.hp(A), 41);
        }
        "Retriever Phoenix" => {
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            t.prefer = "Runeclaw Bear";
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Graveyard);
            assert_eq!(t.hand(A), 1);
        }
        "Rewrite History" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.group(&[y]);
            assert_eq!(t.va(x), 1);
        }
        "Rigo, Streetwise Mentor" => {
            let x = t.add(db, A, n, Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            t.group(&[m]);
            assert_eq!(t.hand(A), 1);
        }
        "Rikala, Homarid King" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            assert_eq!(t.va(x), 1);
        }
        "Riku of Many Paths" => {
            let mut alt = t.clone();
            let body = alt.add(db, A, n, Battlefield);
            let spell = alt.add(db, A, "Boros Charm", Hand);
            alt.count = Some(1);
            alt.free(spell);
            alt.has(body, "Trample");
            alt.pt(body, 4, 4);
            alt.phase(B, Step::Main1);
            assert!(!alt.kw(body, "Trample"));
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Boros Charm", Hand);
            t.free(y);
            assert_eq!(t.lib(A), 29);
        }
        "Rimewall Protector" => {
            let y = t.add(db, A, "Prodigal Sorcerer", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
        }
        "Rith, the Awakener" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            let q = t.tokens("Saproling", 1);
        }
        "River Song" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Opt", Hand);
            t.phase(B, Step::Main1);
            t.cast(y);
            assert_eq!(t.va(x), 1);
        }
        "Riveteers Provocateur" => {
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
        }
        "Riveting Rigger" => {
            let m = t.add(db, A, "Memnite", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(m), Graveyard);
            assert_eq!(t.va(x), 2);
        }
        "Rix Maadi Reveler" => {
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Graveyard);
            assert_eq!(t.hand(A), 1);
        }
        "Robber of the Rich" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            t.group(&[x]);
            assert_eq!(t.lib(B), 29);
        }
        "Robot Domination" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.hp(A), 39);
            assert_eq!(t.va(x), 1);
        }
        "Rock Basilisk" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            t.block(z, x);
            t.phase(A, Step::Main2);
            t.check(t.last(z), Graveyard);
        }
        "Rogue Skycaptain" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            assert_eq!(t.va(x), 1);
        }
        "Rohgahh of Kher Keep" => {
            let x = t.add(db, A, n, Battlefield);
            t.yes = false;
            t.up();
            assert_eq!(t.g.obj(t.last(x)).controller, B);
        }
        "Rohgahh, Kher Keep Overlord" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Kobolds of Kher Keep", Hand);
            t.cast(y);
            let q = t.tokens("Dragon", 1);
        }
        "Rohirrim Chargers" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Glory-Bound Initiate", Battlefield);
            let u = t.add(db, A, "Bonesplitter", Library);
            t.group(&[y]);
            t.check(t.last(u), Battlefield);
        }
        "Roiling Horror" => {
            let x = t.add(db, A, n, Hand);
            t.act(x);
            t.up();
            assert_eq!(t.hp(A), 41);
            assert_eq!(t.hp(B), 39);
        }
        "Rory Williams" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(x), Exile);
            let q = t.tokens("Clue", 1);
        }
        "Rose Room Treasurer" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.free(q);
            let q = t.tokens("Treasure", 1);
        }
        "Rottenmouth Viper" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(x), 1);
            assert_eq!(t.hp(B), 36);
        }
        "Roxi, Publicist to the Stars" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(!t.g.stickers_on(y).is_empty());
        }
        "Runaway Growth" => {
            let f = t.add(db, A, "Forest", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(f));
            let x = t.last(q);
            t.next();
            t.mana(f);
            assert_eq!(t.g.player(A).pool.total(), 2);
        }
        "Runic Armasaur" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Prodigal Sorcerer", Battlefield);
            t.phase(B, Step::Main1);
            let ac=t.legal(y).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets.iter().flatten().any(|&v|v==P(A)))).unwrap();
            t.run(ac);
            assert_eq!(t.hand(A), 1);
        }
        "Rusko, Clockmaker" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let y = t.find(A, "Midnight Clock");
        }
        "Rysorian Badger" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Runeclaw Bear", Graveyard);
            t.hit(x);
            t.check(t.last(z), Exile);
            assert_eq!(t.hp(A), 41);
        }
        "SOLDIER Military Program" => {
            let x = t.add(db, A, n, Battlefield);
            t.phase(A, Step::BeginCombat);
            let q = t.tokens("Soldier", 1);
        }
        "Sab-Sunen, Luxa Embodied" => {
            let x = t.add(db, A, n, Battlefield);
            t.next();
            assert_eq!(t.va(x), 1);
            assert_eq!(t.hand(A), 3);
        }
        "Sabertooth Cobra" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.g.player(B).counters.values().sum::<i32>(), 1);
        }
        "Saheeli, Radiant Creator" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 1);
        }
        "Sala, Deck Boss" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Greenbelt Guardian", Battlefield);
            let a = t
                .legal(y)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { index: 1, .. }))
                .unwrap();
            t.run(a);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::AbilityCopied { .. })));
        }
        "Salacinder and Soot, Rascals" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.held(A, "Rite of Flame");
        }
        "Sanar, Innovative First-Year" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Shock", Library);
            let v = t.add(db, A, "Shock", Library);
            let u = t.add(db, A, "Forest", Library);
            t.next();
            assert!(t.amount(A, Exile) > 0);
        }
        "Sanctuary Warden" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[y.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 1);
            t.g.refresh();
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(y), 0);
            let q = t.tokens("Citizen", 1);
        }
        "Sandcloud Harbinger" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.lib(A), 33);
            assert_eq!(t.lib(B), 33);
        }
        "Sands of Time" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.up();
            t.tap(y, true);
        }
        "Sanguine Soothsayer" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            assert_eq!(t.lib(A), 31);
        }
        "Sarkhan's Whelp" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Sarkhan Vol", Battlefield);
            t.act(y);
            assert_eq!(t.hp(B), 39);
        }
        "Sarkhan, Soul Aflame" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Shivan Dragon", Hand);
            t.cast(y);
            t.has(x, "Flying");
        }
        "Satoru Umezawa" => {
            let mut side = t.clone();
            let s = side.add(db, A, n, Battlefield);
            let z = side.add(db, A, "Runeclaw Bear", Battlefield);
            let h = side.add(db, A, "Wind Drake", Hand);
            side.group(&[z]);
            side.until(|g| g.step == Step::DeclareBlockers && ready(g));
            side.act(h);
            side.check(side.last(h), Battlefield);
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let u = t.add(db, A, "Ninja of the Deep Hours", Hand);
            t.group(&[y]);
            t.until(|g| g.step == Step::DeclareBlockers && ready(g));
            t.act(u);
            assert_eq!(t.hand(A), 2);
        }
        "Sauron, the Necromancer" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            t.group(&[x]);
            t.check(t.last(y), Exile);
            assert_eq!(t.all_tokens(A).len(), 1);
        }
        "Sawtooth Ogre" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let baseline = t.pow(x);
            t.group(&[x]);
            t.block(z, x);
            t.phase(A, Step::Main2);
            assert!(t.g.obj(z).damage == baseline + 1);
        }
        "Scalpelexis" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.lib(B), 0);
        }
        "Scolding Administrator" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Giant Growth", Hand);
            t.spell(q, O(x));
            assert_eq!(t.va(x), 1);
        }
        "Scrapshooter" => {
            let z = t.add(db, B, "Bonesplitter", Battlefield);
            let x = t.add(db, A, n, Hand);
            let u = t
                .legal(x)
                .into_iter()
                .rev()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            t.run(u);
            t.check(t.last(z), Graveyard);
        }
        "Screaming Nemesis" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, O(x));
            assert_eq!(t.hp(B), 38);
        }
        "Scythe Specter" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            t.hit(x);
            t.check(t.last(y), Graveyard);
        }
        "Search the City" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.lib(A), 25);
        }
        "Seedpod Caretaker" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(y), 1);
        }
        "Seifer, Balamb Rival" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            t.until(|g| g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            assert!(t
                .g
                .clone()
                .submit(B, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
        }
        "Sen Triplets" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            t.up();
            t.next();
            assert!(t.can(t.last(y)));
        }
        "Sensational Spider-Man" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.count = Some(0);
            t.group(&[x]);
            t.tap(z, true);
            assert_eq!(t.va(z), 1);
        }
        "Serene Master" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.enemy(z);
            t.block(x, z);
            assert_eq!(t.pow(x), 4);
        }
        "Serene Sleuth" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Clue", 1);
        }
        "Shadow Kin" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Wind Drake", Library);
            t.up();
            assert!(t.lib(A) < 30 && t.lib(B) < 30);
        }
        "Shang-Chi and the Ten Rings" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Divination", Hand);
            t.free(q);
            assert_eq!(t.va(x), 2);
        }
        "Shape Stealer" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            t.block(z, x);
            t.pt(x, 4, 4);
        }
        "Shape of the Wiitigo" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            assert_eq!(t.va(y), 6);
        }
        "Shapeshifter" => {
            t.count = Some(2);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.pow(x), 2);
            t.count = Some(4);
            t.up();
            assert_eq!(t.pow(x), 4);
        }
        "Shapeshifter's Marrow" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Library);
            t.phase(B, Step::Main1);
            t.check(t.last(y), Graveyard);
        }
        "Share the Spoils" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.lib(A), 29);
            assert_eq!(t.lib(B), 29);
        }
        "Shelinda, Yevon Acolyte" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Memnite", Hand);
            t.cast(q);
            let m = t.last(q);
            assert_eq!(t.va(m), 1);
        }
        "Sheoldred's Assimilator" => {
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
        }
        "Shield Broker" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(z), 1);
            assert_eq!(t.g.obj(t.last(z)).controller, A);
        }
        "Shiko and Narset, Unified" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.hp(B), 36);
        }
        "Shuttlecraft Galileo" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Hand);
            t.land(f);
            let q = t.tokens("Officer", 1);
        }
        "Sigarda's Splendor" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.up();
            assert_eq!(t.hand(A), 1);
        }
        "Silver Surfer, Cosmic Voyager" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
            t.end();
            t.check(t.last(y), Battlefield);
        }
        "Sin, Unending Cataclysm" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[x.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 2);
            t.g.refresh();
            t.aim = O(y);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            t.check(t.last(x), Library);
        }
        "Sinister Concierge" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            t.check(t.last(x), Exile);
            t.check(t.last(z), Exile);
        }
        "Sisay's Ingenuity" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            assert_eq!(t.hand(A), 1);
        }
        "Skittish Valesk" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::CoinFlipped { .. })));
        }
        "Slippery Bogbonder" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.has(y, "Hexproof");
        }
        "Sludge Monster" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(z), 1);
        }
        "Smoldering Stagecoach" => {
            let x = t.add(db, A, n, Battlefield);
            let r = t.add(db, A, "Rumbling Baloth", Battlefield);
            let y = t.add(db, A, "Memnite", Library);
            t.act(x);
            t.hit(x);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.check(t.last(y), Battlefield);
        }
        "Smuggler's Share" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Divination", Hand);
            t.phase(B, Step::Main1);
            t.cast(y);
            t.phase(B, Step::End);
            assert_eq!(t.hand(A), 1);
        }
        "Snarlfang Vermin" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            t.block(z, x);
            t.phase(A, Step::Main2);
            t.has(z, "Menace");
        }
        "Snowfall" => {
            let x = t.add(db, A, n, Battlefield);
            let i = t.add(db, A, "Island", Battlefield);
            t.mana(i);
            assert_eq!(t.g.player(A).pool.total(), 2);
        }
        "Solid Ground" => {
            let f = t.add(db, A, "Forest", Battlefield);
            t.aim = O(f);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(f), 4);
        }
        "Soul Echo" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            t.check(t.last(x), Graveyard);
        }
        "Soul Link" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            t.hit(y);
            assert_eq!(t.hp(A), 42);
        }
        "Soul of Emancipation" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Graveyard);
            assert!(t.all_tokens(B).len() == 1);
        }
        "Soulgorger Orgg" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hp(A), 1);
        }
        "Sower of Discord" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.hp(A), 38);
        }
        "Spara's Bodyguard" => {
            let q = t.add(db, A, n, Hand);
            let helper = t.add(db, A, MEM, Hand);
            let mut declined = t.clone();
            declined.count = Some(0);
            declined.cast(q);
            let guard = declined.last(q);
            let shield = mtg_engine::card::CounterKind::Named("SHIELD".into());
            assert_eq!(declined.g.obj(guard).counters.get(&shield), Some(&1));
            declined.cast(helper);
            assert_eq!(declined.va(declined.last(helper)), 0);

            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(x), 0);
            assert_eq!(t.g.perpetual_effects_on(helper).len(), 1);
            t.cast(helper);
            let recipient = t.last(helper);
            assert_eq!(t.g.obj(recipient).counters.get(&shield), Some(&1));
            t.pt(x, 3, 3);
            t.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.pt(x, 4, 4);
            t.phase(B, Step::Main1);
            t.pt(x, 3, 3);
        }
        "Speedbrood Stalker" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Graveyard);
        }
        "Spike Cannibal" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[y.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 2);
            t.g.refresh();
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(y), 0);
            assert_eq!(t.va(x), 3);
        }
        "Spinerock Tyrant" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.hp(B), 36);
        }
        "Sporogenesis" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            t.up();
            assert_eq!(t.va(y), 1);
        }
        "Spotlight Falcon" => {
            let x = t.add(db, A, n, Hand);
            let y = t.add(db, A, "Rumbling Baloth", Graveyard);
            let u = t.add(db, A, "Rumbling Baloth", Graveyard);
            let u = t
                .legal(x)
                .into_iter()
                .rev()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            t.run(u);
            t.held(A, n);
        }
        "Springheart Nantuko" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Hand);
            t.land(f);
            let q = t.tokens("Insect", 1);
        }
        "Sproutwatch Dryad" => {
            let x = t.add(db, A, n, Battlefield);
            let d = t.add(db, A, "Wind Drake", Battlefield);
            t.phase(A, Step::BeginCombat);
            t.has(x, "Flying");
        }
        "Stalked Researcher" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Pacifism", Hand);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.spell(y, O(z));
            t.group(&[x]);
            t.tap(x, true);
        }
        "Stand or Fall" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let u = t.add(db, B, "Runeclaw Bear", Battlefield);
            t.count = Some(1);
            t.phase(A, Step::BeginCombat);
            t.group(&[y]);
            assert!(!t.blocks(y, z) || !t.blocks(y, u));
        }
        "Starfleet Communicator" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.all_tokens(A).len(), 1);
        }
        "Starforged Sword" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let x = t.add(db, A, n, Hand);
            let u = t
                .legal(x)
                .into_iter()
                .rev()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            t.run(u);
            assert!(t.g.obj(t.last(x)).attached_to == Some(y));
        }
        "Starlight Spectacular" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            let r = t.add(db, A, "Rumbling Baloth", Battlefield);
            t.phase(A, Step::BeginCombat);
            assert!(t.pow(y) > 2 || t.pow(m) > 1 || t.pow(r) > 4);
        }
        "Starship Enterprise" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Hand);
            t.land(f);
            assert_eq!(t.va(x), 4);
        }
        "Steel Dromedary" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[x.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 2);
            t.g.refresh();
            t.aim = O(y);
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.va(x), 1);
            assert_eq!(t.va(y), 1);
        }
        "Stigma Lasher" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            let v = t.hp(B);
            let y = t.add(db, B, "Feed the Clan", Hand);
            t.phase(B, Step::Main1);
            t.cast(y);
            assert!(t.hp(B) == v);
        }
        "Stilt-Man, Towering Terror" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Bonesplitter", Battlefield);
            t.hit(x);
            assert_eq!(t.g.obj(t.last(z)).controller, A);
        }
        "Stitcher's Graft" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.equip(x, y);
            t.group(&[y]);
            t.up();
            t.tap(y, true);
        }
        "Stoic Farmer" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.held(A, "Plains");
        }
        "Storied Veteran" => {
            let x = t.add(db, A, n, Graveyard);
            t.free(x);
            assert!(t.va(t.last(x)) == 1);
        }
        "Stromgald Spy" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            t.hit(x);
            assert_eq!(t.hp(B), 40);
        }
        "Strong, the Brutish Thespian" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, O(x));
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 3);
            assert_eq!(t.va(x), 3);
        }
        "Stumpsquall Hydra" => {
            let x = t.add(db, A, n, Hand);
            let mut a = Action::cast(x, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.x = 2
            };
            t.run(a);
            let x = t.last(x);
            assert_eq!(t.va(x), 2);
        }
        "Sundering Sentinel" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hp(B), 38);
            assert_eq!(t.hp(A), 42);
        }
        "Sundering Titan" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.g.battlefield.len() < 29);
        }
        "Sunfrill Imitator" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Colossal Dreadmaw", Battlefield);
            t.aim = O(y);
            t.group(&[x]);
            assert_eq!(t.pow(x), 6);
        }
        "Sunrise Cavalier" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.up();
            assert_eq!(t.va(y), 1);
        }
        "Sunstreak Phoenix" => {
            let x = t.add(db, A, n, Graveyard);
            let y = t.add(db, A, "Brimstone Vandal", Hand);
            t.cast(y);
            t.up();
            t.check(t.last(x), Battlefield);
        }
        "Super-Adaptoid" => {
            let d = t.add(db, A, "Wind Drake", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.has(x, "Flying");
        }
        "Surveillance Monitor" => {
            let y = t.add(db, A, "Rumbling Baloth", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Thopter", 1);
        }
        "Switchgrass Grazer" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            assert_eq!(t.hp(B), 39);
        }
        "Sword of Hours" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.equip(x, y);
            t.group(&[y]);
            assert_eq!(t.va(y), 1);
        }
        "Sworn to the Legion" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
        }
        "Sycorax Commander" => {
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Graveyard);
        }
        "Sylvan Echoes" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, A, "Lash Out", Hand);
            let u = t.add(db, A, "Rumbling Baloth", Library);
            t.spell(y, O(z));
            assert_eq!(t.hand(A), 1);
        }
        "Sylvan Library" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            t.phase(A, Step::Draw);
            assert!(t.lib(A) == 27);
        }
        "Syrix, Carrier of the Flame" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            let u = t.add(db, A, "Raise Dead", Hand);
            t.spell(u, O(y));
            t.end();
            assert!(t.hp(B) < 40);
        }
        "T-45 Power Armor" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 2);
        }
        "TARDIS" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Universal Automaton", Battlefield);
            let r = t.add(db, A, "Rumbling Baloth", Battlefield);
            let u = t.add(db, A, "Memnite", Library);
            t.act(x);
            t.hit(x);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.check(t.last(u), Battlefield);
        }
        "Tahngarth, First Mate" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.hit(x);
            t.enemy(z);
            assert_eq!(t.g.obj(t.last(x)).controller, B);
        }
        "Taigam, Ojutai Master" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            let y = t.add(db, A, "Shock", Hand);
            t.spell(y, P(B));
            t.check(t.last(y), Exile);
        }
        "Takklemaggot" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            t.up();
            assert_eq!(t.va(y), 1);
        }
        "Talion's Throneguard" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Hand);
        }
        "Tallyman of Nurgle" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            t.end();
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.hp(A), 39);
        }
        "Tamiyo's Compleation" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(z));
            let x = t.last(q);
            t.tap(z, true);
        }
        "Taskmaster, Mercenary Mimic" => {
            let x = t.add(db, A, n, Battlefield);
            let d = t.add(db, A, "Wind Drake", Battlefield);
            t.aim = O(d);
            t.next();
            t.has(x, "Flying");
        }
        "Teferi's Realm" => {
            let x = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Bonesplitter", Battlefield);
            t.up();
            assert!(!t.g.battlefield.contains(&a));
        }
        "Temporal Distortion" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Battlefield);
            t.mana(f);
            assert_eq!(t.va(f), 1);
        }
        "Tend to the Kiln" => {
            let y = t.add(db, A, "Shock", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
        }
        "Tester of the Tangential" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[x.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 3);
            t.g.refresh();
            t.aim = O(y);
            t.count = Some(2);
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.va(y), 2);
        }
        "Teysa of the Ghost Council" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Spirit", 1);
        }
        "The Beast, Deathless Prince" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.g.obj(t.last(z)).controller, A);
            t.has(z, "Haste");
        }
        "The Borg Queen" => {
            let z = t.add(db, B, "Runeclaw Bear", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Battlefield);
            assert_eq!(t.g.obj(t.last(z)).controller, A);
        }
        "The Crimson Avenger" => {
            let y = t.add(db, B, "Shock", Hand);
            let v = t.add(db, A, "Memnite", Library);
            let u = t.add(db, A, "Shock", Library);
            t.phase(B, Step::Main1);
            t.submit(Action::cast(y, vec![P(A)]));
            if four {
                for p in [B, c, d] {
                    assert_eq!(t.g.pending().player(), Some(p));
                    t.submit(Action::Pass);
                }
                assert_eq!(t.g.pending().player(), Some(A));
            } else {
                t.submit(Action::Pass);
            }
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.events.iter().any(|e| matches!(e, Event::Shuffled { .. })));
        }
        "The Cyber-Controller" => {
            let y = t.add(db, B, "Runeclaw Bear", Library);
            let x = t.add(db, A, n, Hand);
            let mut a = Action::cast(x, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.x = 2
            };
            t.run(a);
            let x = t.last(x);
            t.check(t.last(y), Battlefield);
        }
        "The Dalek Emperor" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.phase(A, Step::BeginCombat);
            t.check(t.last(z), Graveyard);
        }
        "The Duke of Midrange" => {
            let z = t.add(db, B, "Runeclaw Bear", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Graveyard);
        }
        "The Flood of Mars" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            t.group(&[x]);
            assert_eq!(t.va(y), 1);
        }
        "The Fourteenth Doctor" => {
            let y = t.add(db, A, "The Seventh Doctor", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Graveyard);
        }
        "The Ghoul, Gunslinger" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert_eq!(t.g.player(B).counters.values().sum::<i32>(), 2);
        }
        "The Kingpin of Crime" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Horned Turtle", Battlefield);
            t.hit(y);
            assert_eq!(t.hp(A), 38);
            assert_eq!(t.hp(B), 36);
        }
        "The Master of Cuisine" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            let q = t.tokens("Food", 1);
        }
        "The Master, Gallifrey's End" => {
            let x = t.add(db, A, n, Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(m));
            t.check(t.last(m), Exile);
        }
        "The Necrobloom" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Hand);
            t.land(f);
            let q = t.tokens("Plant", 1);
        }
        "The Ozolith" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[y.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 2);
            t.g.refresh();
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            assert_eq!(t.va(x), 2);
        }
        "The Second Doctor" => {
            let x = t.add(db, A, n, Battlefield);
            t.end();
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.hand(B), 1);
        }
        "The Seventh Doctor" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            t.group(&[x]);
            let q = t.tokens("Clue", 2);
        }
        "The Temporal Anchor" => {
            let x = t.add(db, A, n, Battlefield);
            t.until(|g| {
                matches!(
                    g.pending(),
                    Decision::Arrange {
                        purpose: Purpose::Scry,
                        ..
                    }
                )
            });
            t.submit(Action::Arrange {
                piles: vec![
                    vec![],
                    t.g.player(A)
                        .library
                        .iter()
                        .rev()
                        .copied()
                        .take(2)
                        .collect(),
                ],
            });
            t.until(ready);
            assert!(t.lib(A) < 30);
        }
        "The Ten Rings" => {
            let x = t.add(db, A, n, Battlefield);
            t.end();
            assert_eq!(t.hand(A), 10);
        }
        "The Thing" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.va(x), 4);
        }
        "The Toymaker's Trap" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            assert!(t.last(x) != x || t.hand(A) == 1);
        }
        "The Twelfth Doctor" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Doublecast", Hand);
            t.cast(y);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.va(x), 1);
        }
        "The Ur-Sphinx" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            assert_eq!(t.lib(A), 29);
            assert_eq!(t.lib(B), 29);
        }
        "The War Doctor" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, A, "Swords to Plowshares", Hand);
            t.spell(y, O(z));
            assert_eq!(t.va(x), 1);
        }
        "The Watcher in the Water" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Opt", Hand);
            t.phase(B, Step::Main1);
            if four {
                for p in [B, c, d] {
                    assert_eq!(t.g.pending().player(), Some(p));
                    t.submit(Action::Pass);
                }
                assert_eq!(t.g.pending().player(), Some(A));
            } else {
                t.submit(Action::Pass);
            }
            t.cast(y);
            let q = t.tokens("Tentacle", 1);
        }
        "The Wise Mothman" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 1);
            assert_eq!(t.g.player(B).counters.values().sum::<i32>(), 1);
        }
        "Thelon's Curse" => {
            let x = t.add(db, A, n, Battlefield);
            let d = t.add(db, A, "Wind Drake", Battlefield);
            t.group(&[d]);
            t.up();
            t.tap(d, false);
        }
        "Thunderous Orator" => {
            let x = t.add(db, A, n, Battlefield);
            let d = t.add(db, A, "Wind Drake", Battlefield);
            t.group(&[x]);
            t.has(x, "Flying");
        }
        "Tidal Influence" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            assert_eq!(t.va(x), 1);
        }
        "Tide of War" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[y]);
            t.block(z, y);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::CoinFlipped { .. })));
        }
        "Tidus, Yuna's Guardian" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            let x = t.add(db, A, n, Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[y.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 1);
            t.g.refresh();
            t.aim = O(y);
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.va(y), 0);
        }
        "Tiller of Flesh" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Giant Growth", Hand);
            t.spell(q, O(y));
            let q = t.tokens("Incubator", 1);
        }
        "Timesifter" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Rumbling Baloth", Library);
            t.phase(B, Step::Upkeep);
            t.check(t.last(y), Exile);
        }
        "Timothar, Baron of Bats" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Vampire Nighthawk", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            t.check(t.last(y), Exile);
            let q = t.tokens("Bat", 1);
        }
        "Tippy-Toe, Terrific Partner" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Feed the Clan", Hand);
            t.cast(y);
            t.end();
            assert_eq!(t.hand(A), 1);
        }
        "Tom Bombadil" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Raft Saga", Hand);
            let u = t.add(db, A, "Raft Saga", Library);
            t.cast(y);
            assert_ne!(t.last(u), u);
        }
        "Topography Tracker" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Map", 1);
        }
        "Torgaar, Famine Incarnate" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            if four {
                assert_eq!(t.hp(B), 20);
            } else {
                assert_eq!(t.hp(B), 10);
            }
        }
        "Torment of Scarabs" => {
            let q = t.add(db, A, n, Hand);
            t.spell(q, P(B));
            let x = t.last(q);
            t.yes = false;
            t.phase(B, Step::Main1);
            assert_eq!(t.hp(B), 37);
        }
        "Tranquil Frillback" => {
            let z = t.add(db, B, "Bonesplitter", Battlefield);
            t.aim = O(z);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Graveyard);
        }
        "Treefolk Mystic" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let u = t.add(db, A, "Unholy Strength", Hand);
            t.spell(u, O(z));
            t.group(&[x]);
            t.block(z, x);
            t.check(t.last(u), Graveyard);
        }
        "Treva, the Renewer" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Raging Goblin", Battlefield);
            t.hit(x);
            assert_eq!(t.hp(A), 41);
        }
        "Triskaidekaphobia" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            assert_eq!(t.hp(A), 41);
            assert_eq!(t.hp(B), 41);
        }
        "Triumphant Getaway" => {
            let z = t.add(db, B, "Runeclaw Bear", Library);
            let u = t.add(db, B, "Rumbling Baloth", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Exile);
            t.check(t.last(u), Exile);
        }
        "Trouble in Pairs" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Opt", Hand);
            t.phase(B, Step::Main1);
            t.cast(y);
            assert_eq!(t.hand(A), 1);
        }
        "Trueheart Twins" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Glory-Bound Initiate", Battlefield);
            let baseline = t.pow(x);
            t.group(&[y]);
            assert_eq!(t.pow(x), baseline + 1);
        }
        "Turf War" => {
            let x = t.add(db, A, n, Hand);
            let f = t.add(db, A, "Forest", Battlefield);
            let z = t.add(db, B, "Forest", Battlefield);
            t.submit(Action::cast(x, vec![]));
            t.until(|g| matches!(g.pending(), Decision::PickTargets { .. }));
            t.run(Action::PickTargets {
                targets: vec![O(f), O(z)],
            });
            assert_eq!(t.va(f), 1);
            assert_eq!(t.va(z), 1);
        }
        "Turncoat Kunoichi" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Exile);
        }
        "Tuvok, Chief Tactical Officer" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.enemy(z);
            if four {
                for p in [B, c, d] {
                    assert_eq!(t.g.pending().player(), Some(p));
                    t.submit(Action::Pass);
                }
                assert_eq!(t.g.pending().player(), Some(A));
            } else {
                t.submit(Action::Pass);
                t.submit(Action::Pass);
            }
            t.aim = P(PlayerId(2));
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t
                .g
                .combat
                .as_ref()
                .unwrap()
                .attackers
                .contains(&(z, P(PlayerId(2)))));
        }
        "Twenty-Toed Toad" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            t.group(&[y, m]);
            assert_eq!(t.va(x), 1);
            assert_eq!(t.hand(A), 1);
        }
        "Twins of Discord" => {
            let x = t.add(db, A, n, Battlefield);
            let before = t.add(db, A, MEM, Hand);
            t.cast(before);
            assert_eq!(t.pow(t.last(before)), 1);
            let shock = t.add(db, A, SH, Hand);
            t.spell(shock, P(B));
            let after = t.add(db, A, MEM, Hand);
            t.cast(after);
            let entered = t.last(after);
            t.still(entered);
            assert_eq!(
                t.g.obj(entered)
                    .counters
                    .get(&mtg_engine::card::CounterKind::P1P1),
                Some(&2)
            );
            assert_eq!(t.pow(entered), 3);
            let colored = t.add(db, A, BEAR, Hand);
            t.cast(colored);
            assert_eq!(t.pow(t.last(colored)), 2);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.count = Some(1);
            t.group(&[y]);
            assert!(!t.blocks(y, z));
        }
        "Two-Headed Giant" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::CoinFlipped { .. })));
        }
        "Tyvar the Bellicose" => {
            let x = t.add(db, A, n, Battlefield);
            let l = t.add(db, A, "Llanowar Elves", Battlefield);
            t.group(&[l]);
            t.has(l, "Deathtouch");
        }
        "Ugin's Mastery" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            assert_eq!(t.lib(A), 29);
        }
        "Ulalek, Fused Atrocity" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Eldrazi Mimic", Hand);
            t.cast(y);
            assert_eq!(t.all_tokens(A).len(), 1);
        }
        "Ulamog, the Defiler" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.lib(B), 15);
        }
        "Uldaros Theorix" => {
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
        }
        "Ultima, Origin of Oblivion" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Battlefield);
            t.aim = O(f);
            t.group(&[x]);
            assert_eq!(t.va(f), 1);
        }
        "Unbound Flourishing" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Stonecoil Serpent", Hand);
            t.cast_x(y, 2);
            let u = t.find(A, "Stonecoil Serpent");
            assert_eq!(t.va(u), 4);
        }
        "Underbridge Warlock" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            let r = t.add(db, A, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(m));
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(r));
            t.end();
            assert_eq!(t.hp(A), 45);
            assert_eq!(t.hp(B), 35);
        }
        "Unstable Shapeshifter" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Wind Drake", Hand);
            t.free(q);
            t.has(x, "Flying");
        }
        "Urabrask, Heretic Praetor" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            t.up();
            t.check(t.last(y), Exile);
        }
        "Urborg Scavengers" => {
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
            assert_eq!(t.va(x), 1);
        }
        "Urdnan, Dromoka Warrior" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(y), 1);
        }
        "Ursine Monstrosity" => {
            let x = t.add(db, A, n, Battlefield);
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.lib(A), 29);
            t.has(x, "Indestructible");
        }
        "Urza's Construction Drone" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.lib(A), 33);
        }
        "Vaan, Street Thief" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Merfolk Windrobber", Battlefield);
            t.hit(y);
            assert_eq!(t.lib(B), 28);
        }
        "Vadrik, Astral Archmage" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.up();
            assert_eq!(t.va(x), 1);
        }
        "Vaevictis Asmadi, the Dire" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(y);
            t.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.submit(Action::DeclareAttackers {
                attackers: vec![(x, P(B))],
            });
            t.until(|g| matches!(g.pending(), Decision::PickTargets { .. }));
            t.run(Action::PickTargets {
                targets: vec![O(y), O(z)],
            });
            t.check(t.last(y), Graveyard);
            t.check(t.last(z), Graveyard);
        }
        "Val, Marooned Surveyor" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Opt", Hand);
            t.free(q);
            assert_eq!(t.hp(B), 38);
            assert_eq!(t.hp(A), 42);
        }
        "Varchild's War-Riders" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            assert!(t.all_tokens(B).len() == 1);
        }
        "Veiled Ascension" => {
            let y = t.add(db, A, "Willbender", Hand);
            let y = t.mask(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.has(y, "Flying");
        }
        "Veiled Crocodile" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.pt(x, 4, 4);
        }
        "Veiled Serpent" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            t.phase(B, Step::Main1);
            t.cast(y);
            t.pt(x, 4, 4);
        }
        "Veiling Oddity" => {
            let x = t.add(db, A, n, Hand);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.act(x);
            t.next();
            t.next();
            t.next();
            t.next();
            t.group(&[y]);
            assert!(!t.blocks(y, z));
        }
        "Veilstone Amulet" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Shock", Hand);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.submit(Action::Pass);
            assert!(!t.legal(z).iter().any(|a|matches!(a,Action::Cast{choices,..}if choices.targets.iter().flatten().any(|&v|v==O(y)))));
        }
        "Venom" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Colossal Dreadmaw", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            t.group(&[y]);
            t.block(z, y);
            t.phase(A, Step::Main2);
            t.check(t.last(z), Graveyard);
        }
        "Verrak, Warped Sengir" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Greed", Battlefield);
            t.act(y);
            assert_eq!(t.hand(A), 2);
            assert_eq!(t.hp(A), 36);
        }
        "Vexing Radgull" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.g.player(B).counters.values().sum::<i32>(), 2);
        }
        "Vial Smasher the Fierce" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.free(q);
            if four {
                let mut life = [t.hp(B), t.hp(c), t.hp(d)];
                life.sort();
                assert_eq!(life, [38, 40, 40]);
                assert_eq!(t.hp(A), 40);
            } else {
                assert_eq!(t.hp(B), 38);
            }
        }
        "Victor, Valgavoth's Seneschal" => {
            let x = t.add(db, A, n, Battlefield);
            t.all = true;
            let v = t.add(db, A, "Glorious Anthem", Hand);
            t.cast(v);
            assert!(t.amount(A, Graveyard) == 2);
        }
        "Vigorous Farming" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Forest", Library);
            t.end();
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
        }
        "Vile Mutilator" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let x = t.add(db, A, n, Hand);
            t.free(x);
            t.check(t.last(z), Graveyard);
        }
        "Vincent, Vengeful Atoner" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.hit(y);
            assert_eq!(t.va(x), 1);
        }
        "Virulent Silencer" => {
            let x = t.add(db, A, n, Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            t.hit(m);
            assert_eq!(t.g.player(B).counters.values().sum::<i32>(), 2);
        }
        "Visions of Phyrexia" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            t.up();
            t.check(t.last(y), Exile);
        }
        "Vitu-Ghazi Inspector" => {
            let x = t.add(db, A, n, Hand);
            let y = t.add(db, A, "Rumbling Baloth", Graveyard);
            let u = t.add(db, A, "Rumbling Baloth", Graveyard);
            let u = t
                .legal(x)
                .into_iter()
                .rev()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            t.run(u);
            assert_eq!(t.hp(A), 42);
        }
        "Vizier of the Anointed" => {
            let y = t.add(db, A, "Sacred Cat", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Graveyard);
        }
        "Vizier of the True" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, A, "Glory-Bound Initiate", Battlefield);
            t.group(&[y]);
            t.tap(z, true);
        }
        "Vodalian Mindsinger" => {
            let z = t.add(db, B, "Memnite", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.g.obj(t.last(z)).controller, A);
        }
        "Volatile Rig" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, O(x));
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::CoinFlipped { .. })));
        }
        "Voltstorm Angel" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 3);
            t.phase(A, Step::BeginCombat);
            t.has(x, "Lifelink");
            t.has(x, "Vigilance");
        }
        "Vraska, the Silencer" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(z));
            t.check(t.last(z), Battlefield);
            assert_eq!(t.g.obj(t.last(z)).controller, A);
        }
        "Võx, Child of the Collective" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let p = t.spell_mana();
            let y = t.add(db, A, "Silver Myr", Hand);
            t.cast(y);
            if four {
                assert!(t.spell_mana() == p);
            } else {
                assert!(t.spell_mana() == p + 1);
            }
        }
        "Wall Crawl" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Spider", 1);
            assert_eq!(t.hp(A), 41);
            let defender = t.add(db, B, "Wall of Wood", Battlefield);
            assert!(!t.g.can_block(defender, q[0]));
        }
        "Wall of Caltrops" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Wall of Wood", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.enemy(z);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            t.run(Action::DeclareBlockers {
                blocks: vec![(x, z), (y, z)],
            });
            t.has(x, "Banding");
        }
        "Wall of Dust" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let w = t.add(db, B, "Runeclaw Bear", Battlefield);
            t.enemy(z);
            t.block(x, z);
            t.until(|g| g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            assert!(t
                .g
                .clone()
                .submit(
                    B,
                    Action::DeclareAttackers {
                        attackers: vec![(z, P(A))]
                    }
                )
                .is_err());
        }
        "Wanderwine Prophets" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            t.phase(A, Step::Upkeep);
            assert_eq!(t.lib(B), 30);
        }
        "Watchful Naga" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            assert_eq!(t.hand(A), 1);
        }
        "Waterspout Weavers" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, n, Library);
            let m = t.add(db, A, "Memnite", Battlefield);
            t.up();
            t.has(m, "Flying");
        }
        "Way of the Healer" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Jace", 1);
            assert!(t.va(q[0]) == 5);
        }
        "Weatherlight Compleated" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            assert_eq!(t.va(x), 1);
        }
        "Weaver of Lies" => {
            let x = t.add(db, A, n, Hand);
            let y = t.add(db, A, "Willbender", Battlefield);
            t.aim = O(y);
            t.flip(x);
            assert!(t.g.is_face_down(y));
        }
        "Web of Inertia" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.until(|g| g.active == B && g.step == Step::BeginCombat && ready(g));
            t.until(|g| {
                g.step == Step::Main2 || matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            if four {
                assert!(!t.g.can_attack(z, P(A)));
                assert!(t.g.can_attack(z, P(c)) && t.g.can_attack(z, P(d)));
            } else {
                assert!(t.g.step == Step::Main2);
            }
        }
        "Wedding Ring" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.all_tokens(B).len() == 1);
        }
        "Wee Champion" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Make a      Splash", Hand);
            let baseline = t.pow(x);
            t.cast(y);
            assert!(t.pow(x) > baseline);
        }
        "Whirlwind, Killer Cyclone" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, A, "Raging Goblin", Hand);
            t.cast(y);
            let u = t.find(A, "Raging Goblin");
            t.group(&[u]);
            assert!(!t.blocks(u, z));
        }
        "Whiskervale Forerunner" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let q = t.add(db, A, "Giant Growth", Hand);
            t.spell(q, O(x));
            t.check(t.last(y), Battlefield);
        }
        "White Plume Adventurer" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.lib(A), 29);
        }
        "Wiitigo" => {
            let x = t.add(db, A, n, Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[x.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 2);
            t.g.refresh();
            t.up();
            assert_eq!(t.va(x), 1);
        }
        "Wild Evocation" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Forest", Hand);
            t.up();
            t.check(t.last(y), Battlefield);
        }
        "Wildgrove Summoner" => {
            let y = t.add(db, A, "Forest", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
        }
        "Willie Lumpkin, Postman" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.hand(B), 1);
        }
        "Windshaper Planetar" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.enemy(z);
            if four {
                for p in [B, c, d] {
                    assert_eq!(t.g.pending().player(), Some(p));
                    t.submit(Action::Pass);
                }
                assert_eq!(t.g.pending().player(), Some(A));
            } else {
                t.submit(Action::Pass);
                t.submit(Action::Pass);
            }
            t.aim = P(PlayerId(2));
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t
                .g
                .combat
                .as_ref()
                .unwrap()
                .attackers
                .contains(&(z, P(PlayerId(2)))));
        }
        "Wistfulness" => {
            let z = t.add(db, B, "Bonesplitter", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Exile);
        }
        "Wolverine, Fierce Fighter" => {
            let z = t.add(db, B, "Memnite", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Graveyard);
        }
        "Worms of the Earth" => {
            let x = t.add(db, A, n, Battlefield);
            t.phase(B, Step::Main1);
            t.check(t.last(x), Graveyard);
        }
        "Wyll, Blade of Frontiers" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Contact Other Plane", Hand);
            t.cast(y);
            assert_eq!(t.va(x), 1);
        }
        "Xanathar, Guild Kingpin" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Library);
            let v = t.add(db, B, "Forest", Library);
            t.up();
            t.phase(A, Step::Main1);
            assert!(t.can(t.last(y)));
        }
        "Xantid Swarm" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Shock", Hand);
            t.group(&[x]);
            t.submit(Action::Pass);
            assert!(!t.can(y));
        }
        "Xathrid Demon" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.up();
            t.check(t.last(y), Graveyard);
            assert_eq!(t.hp(B), 38);
        }
        "Xolatoyac, the Smiling Flood" => {
            let f = t.add(db, A, "Forest", Battlefield);
            t.aim = O(f);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(f), 1);
        }
        "Yarus, Roar of the Old Gods" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Willbender", Hand);
            let y = t.mask(y);
            t.next();
            t.hit(y);
            assert_eq!(t.hand(A), 2);
        }
        "Yasharn, Implacable Earth" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.held(A, "Forest");
            t.held(A, "Plains");
        }
        "Yedora, Grave Gardener" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            t.check(t.last(y), Battlefield);
            assert_ne!(t.last(y), y);
        }
        "Yidaro, Wandering Monster" => {
            let x = t.add(db, A, n, Hand);
            t.act(x);
            t.check(t.last(x), Library);
        }
        "Yidris, Maelstrom Wielder" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Memnite", Library);
            t.hit(x);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.check(t.last(y), Battlefield);
        }
        "Yuriko, Blade of the Mighty" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.group(&[y]);
            t.has(y, "DoubleStrike");
        }
        "Yusri, Fortune's Flame" => {
            let x = t.add(db, A, n, Battlefield);
            t.count = Some(1);
            t.group(&[x]);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::CoinFlipped { .. })));
        }
        "Zaffai, Thunder Conductor" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Tidings", Hand);
            t.cast(y);
            let q = t.tokens("Elemental", 1);
        }
        "Zimone, Mystery Unraveler" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Hand);
            t.land(f);
            assert_eq!(t.lib(A), 28);
        }
        "Zndrsplt, Eye of Wisdom" => {
            let x = t.add(db, A, n, Battlefield);
            t.phase(A, Step::BeginCombat);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::CoinFlipped { .. })));
        }
        "Zuko, Conflicted" => {
            let x = t.add(db, A, n, Battlefield);
            t.next();
            assert_eq!(t.hp(A), 38);
        }
        "Zurgo Stormrender" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Raise the Alarm", Hand);
            t.cast(y);
            let q = t.tokens("Soldier", 2);
            let y = q[0];
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            assert_eq!(t.hp(B), 39);
        }
        "Zurgo and Ojutai" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Shivan Dragon", Battlefield);
            t.hit(y);
            assert_eq!(t.hand(A), 2);
        }
        "Zurzoth, Chaos Rider" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            assert!(t.events.iter().any(|e| matches!(e, Event::Drew { .. })));
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::Discarded { .. })));
        }
        "_____ Balls of Fire" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(!t.g.stickers_on(x).is_empty());
        }
        "_____ _____ Rocketship" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(!t.g.stickers_on(x).is_empty());
        }
        "Éowyn, Lady of Rohan" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            t.phase(A, Step::BeginCombat);
            t.has(y, "FirstStrike");
        }
        _ => panic!("missing trigger test {n}"),
    }
}
