//! Real cast, upkeep, combat, trigger and delayed resolution scenarios for batch 215.
use super::*;
use mtg_engine::{decision::Opt, mana::Color, scenario, Event, Zone};
use mtg_engine::{
    Target::{Object as O, Player as P},
    Zone::{Battlefield, Exile, Graveyard, Hand, Library},
};
use serde_json::json;
const BEAR: &str = "Runeclaw Bear";
const BAL: &str = "Rumbling Baloth";
const MEM: &str = "Memnite";
const ZOMBIE: &str = "Walking Corpse";
const DRAKE: &str = "Wind Drake";
const R: &str = "Mountain";
const I: &str = "Island";
const W: &str = "Plains";
const S: &str = "Swamp";
const F: &str = "Forest";
const V: &str = "Elite Vanguard";
const SH: &str = "Shock";
const AX: &str = "Bonesplitter";
const G: &str = "Giant Growth";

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
        for _ in 0..250 {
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
pub(super) fn check(_: Game, row: &Value, db: &mut mtg_engine::CardDb) {
    let n = row["name"].as_str().unwrap();
    let top = [F, I, R, W, S].repeat(6);
    let a = [F, W, I, R, S, "Wastes"].repeat(4);
    let mut spec = json!({"name":"mechanic","start":{"turn":5,"active":0,"phase":"main1"},"players":[{"life":40,"library":top,"battlefield":a},{"life":40,"library":top,"battlefield":[F,R,W,I,S]}]});

    if n=="Balduvian Fallen"{spec["players"][0]["battlefield"]=json!([R,S,R,S]);}
    if matches!(n, "Barbarian Outcast" | "Bog Serpent" | "Boreas Charger") {
        spec["players"][0]["battlefield"] = json!([F, R, I, W]);
    }
    if n == "Bog Serpent" {
        spec["players"][0]["battlefield"] =
            json!([F, R, I, W, F, R, I, W, "City of Brass", "City of Brass"]);
    }
    if n == "Dandân" {
        spec["players"][0]["battlefield"] =
            json!([W, R, S, F, F, W, "City of Brass", "City of Brass"]);
    }
    if n == "Boreas Charger" {
        spec["players"][0]["battlefield"] = json!([S, S, F]);
    }
    if n == "Suppressor Skyguard" {
        spec["players"]
            .as_array_mut()
            .unwrap()
            .push(json!({"life":40,"library":top,"battlefield":[F,R,W,I,S]}));
    }
    if n == "Second Chance" {
        spec["players"][0]["life"] = json!(5);
    }
    if n == "Space Marine Scout" {
        spec["players"][0]["battlefield"] = json!([W, W, W]);
    }
    if n == "Resolute Archangel" {
        spec["players"][0]["life"] = json!(10);
    }
    if n == "Ramses, Assassin Lord" {
        spec["players"][1]["life"] = json!(2);
    }
    if n == "The Cheese Stands Alone" {
        spec["players"][0]["battlefield"] = json!([]);
    }
    if n == "Test of Endurance" {
        spec["players"][0]["life"] = json!(50);
    }
    if n == "Opal Avenger" {
        spec["players"][0]["life"] = json!(10);
    }
    if matches!(n, "Manta Ray" | "Sea Serpent" | "Slipstream Serpent") {
        spec["players"][0]["battlefield"] =
            json!([W, S, R, F, R, F, "City of Brass", "City of Brass"]);
    }
    if n == "Gorilla Pack" {
        spec["players"][0]["battlefield"] = json!([W, S, R, I, "City of Brass", "City of Brass"]);
    }
    if n == "Georgiou, Terran Emperor" {
        spec["players"][0]["life"] = json!(3);
    }
    if n == "Darksteel Reactor" {
        spec["players"][0]["library"] = json!([F].repeat(70));
    }
    if n == "Clay Champion" {
        spec["players"][0]["battlefield"] = json!([W, W, F, F]);
    }
    if n == "Battle of Wits" {
        spec["players"][0]["library"] = json!([F].repeat(201));
    }
    let mut t = Test {
        g: scenario::build(db, &serde_json::from_value(spec).unwrap()).unwrap(),
        events: vec![],
        aim: P(B),
        prefer: "",
        all: false,
        yes: true,
        count: None,
    };
    if n == "Dragonsoul Prodigy" && db.get("Feral Deathgorger").is_err() {
        db.add_custom_card("Name:Feral Deathgorger\nManaCost:5 B\nTypes:Creature Dragon\nPT:3/5\nK:Flying\nK:Deathtouch\nT:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | Execute$ TrigExile | TriggerDescription$ When this creature enters, exile up to two target cards from a single graveyard.\nSVar:TrigExile:DB$ ChangeZone | ValidTgts$ Card | TgtZone$ Graveyard | TargetMin$ 0 | TargetMax$ 2 | TargetsWithSameController$ True | TgtPrompt$ Select up to two target cards from a single graveyard | Origin$ Graveyard | Destination$ Exile\nAlternateMode:Omen\nOracle:Flying, deathtouch\\nWhen this creature enters, exile up to two target cards from a single graveyard.\nALTERNATE\nName:Dusk Sight\nManaCost:1 B\nTypes:Sorcery Omen\nA:SP$ PutCounter | ValidTgts$ Creature | TargetMin$ 0 | TargetMax$ 1 | TgtPrompt$ Select up to one target creature | CounterType$ P1P1 | CounterNum$ 1 | SubAbility$ DBDraw | SpellDescription$ Put a +1/+1 counter on up to one target creature. Draw a card.\nSVar:DBDraw:DB$ Draw | Defined$ You | NumCards$ 1\nOracle:Put a +1/+1 counter on up to one target creature. Draw a card. (Then shuffle this card into its owner's library.)\n");
    }
    if matches!(
        n,
        "Indris, the Hydrostatic Surge"
            | "Jewel Mine Overseer"
            | "Gyox, Brutal Carnivora"
            | "Razor Demon"
            | "Sphinx Ambassador"
            | "Tajic, Legion's Valor"
            | "Vona de Iedo, the Antifex"
            | "Cheering Fanatic"
            | "Contagion Dispenser"
            | "Current Curriculum"
            | "Dazzling Flameweaver"
            | "Dragonsoul Prodigy"
            | "Lae'zel, Githyanki Warrior"
    ) {
        use std::sync::{Arc, OnceLock};
        static INDEX: OnceLock<Arc<mtg_engine::db::CardLibrary>> = OnceLock::new();
        let index = INDEX
            .get_or_init(|| Arc::new(mtg_engine::db::CardLibrary::new(mtgb_sa::catalog_db(&[]))));
        t.g.set_card_library(index.clone());
    }
    if matches!(
        n,
        "Chong and Lily, Nomads" | "Garnet, Princess of Alexandria"
    ) {
        db.add_custom_card(
            "Name:Journey test Saga\nManaCost:1 W\nTypes:Enchantment Saga\nOracle:\n",
        );
    }
    if matches!(n, "Lae'zel, Githyanki Warrior" | "Wyll, Pact-Bound Duelist") {
        for (code, land) in [("W", W), ("U", I), ("B", S), ("R", R), ("G", F)] {
            let mut h = t.clone();
            let x = h.add(db, A, n, Battlefield);
            h.add(db, A, land, Hand);
            h.prefer = land;
            let other = h.add(db, A, BEAR, Battlefield);
            if n.starts_with("Lae") {
                let grave = h.add(db, A, ZOMBIE, Graveyard);
                let seek = h.add(db, A, DRAKE, Library);
                let from = h.add(db, B, V, Library);
                let hand = h.add(db, A, MEM, Hand);
                h.act(x);
                h.pt(x, 3, 6);
                match code {
                    "W" => h.check(h.last(seek), Hand),
                    "U" => {
                        h.held(A, V);
                        h.check(from, Library);
                    }
                    "B" => h.check(h.last(grave), Battlefield),
                    "R" => {
                        h.tokens("Soldier", 2);
                    }
                    "G" => {
                        h.pt(other, 3, 3);
                        assert!(!h.g.perpetual_effects_on(hand).is_empty());
                    }
                    _ => unreachable!(),
                }
            } else {
                let grave = h.add(db, A, BAL, Graveyard);
                let instant = h.add(db, A, SH, Graveyard);
                h.aim = if code == "W" { O(grave) } else { P(B) };
                h.act(x);
                h.check(h.last(other), Graveyard);
                match code {
                    "W" => {
                        let y = h.last(grave);
                        h.check(y, Battlefield);
                        h.has(y, "Haste");
                        h.end();
                        h.check(h.last(y), Graveyard);
                    }
                    "U" => h.check(h.last(instant), Hand),
                    "B" => {
                        assert_eq!(h.hp(B), 35);
                        h.hands(0, 0);
                    }
                    "R" => {
                        h.end();
                        assert_eq!(
                            h.events
                                .iter()
                                .filter(|e| matches!(
                                    e,
                                    Event::StepBegan {
                                        step: Step::BeginCombat,
                                        active: A,
                                        ..
                                    }
                                ))
                                .count(),
                            2
                        );
                    }
                    "G" => {
                        h.pt(x, 8, 8);
                        h.has(x, "Trample");
                    }
                    _ => unreachable!(),
                }
            }
            h.dead(A, land);
            let face = mtgb_sa::specialized(h.name(x)).unwrap();
            assert_eq!(face.state, format!("Specialize{code}"));
            assert_eq!(face.base, n);
            assert!(face.zh.chars().any(|c| ('一'..='龥').contains(&c)));
        }
    }

    match n {
        "Aang, Airbending Master" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
            assert!(t.can(t.last(y)));
            t.up();
            let q = t.tokens("Ally", 1);
        }
        "Abby, Merciless Soldier" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Zombie", 3);
            assert!(t.g.obj(x).controller == B);
        }
        "Abigale, Eloquent First-Year" => {
            let d = t.add(db, A, "Wind Drake", Battlefield);
            t.aim = O(d);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(d), 3);
            t.has(d, "Flying");
            t.has(d, "FirstStrike");
            t.has(d, "Lifelink");
        }
        "Acquired Mutation" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            t.hit(y);
            assert!(t.g.player(B).counters.values().sum::<i32>() == 2);
        }
        "Adder-Staff Boggart" => {
            let y = t.add(db, A, "Rumbling Baloth", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(x), 1);
        }
        "Admiral Beckett Brass" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Deadeye Tracker", Battlefield);
            let u = t.add(db, A, "Deadeye Tracker", Battlefield);
            let v = t.add(db, A, "Deadeye Tracker", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            t.group(&[y, u, v]);
            t.end();
            assert!(t.g.obj(z).controller == A);
        }
        "Adrenaline Jockey" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Greenbelt Guardian", Battlefield);
            let a = t
                .legal(y)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { index: 1, .. }))
                .unwrap();
            t.run(a);
            assert_eq!(t.va(x), 1);
            t.phase(B, Step::Main1);
            t.submit(Action::Pass);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.hp(A), 36);
        }
        "Advancing the Spirit" => {
            let y = t.add(db, A, "Brave Brawler", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hand(A), 1);
            let v = t.spell_mana();
            t.act(y);
            assert!(t.spell_mana() == v);
        }
        "Aegis of the Legion" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.equip(x, y);
            t.group(&[y, m]);
            assert_eq!(t.va(m), 2);
        }
        "Aerith, Last Ancient" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            t.hit(x);
            t.end();
            t.check(t.last(y), Hand);
        }
        "Aether Searcher" => {
            let y = t.add(db, A, "Runeclaw Bear", Library);
            t.g.set_deck_note(
                A,
                n,
                mtg_engine::deck_notes::DeckNote {
                    names: vec![BEAR.into()],
                    ..Default::default()
                },
            );
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Battlefield);
        }
        "Aetherborn Marauder" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[y.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 2);
            t.g.refresh();
            t.count = Some(2);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(x), 2);
            assert_eq!(t.va(y), 0);
        }
        "Agrus Kos, Eternal Soldier" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let v = t.add(db, A, "Brave-Kin Duo", Battlefield);
            let ac=t.legal(v).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets.iter().flatten().any(|&v|v==O(x)))).unwrap();
            t.run(ac);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::AbilityCopied { .. })));
            assert_eq!(t.pow(y), 3);
        }
        "Airtight Alibi" => {
            let l = t.add(db, A, "Llanowar Elves", Battlefield);
            t.mana(l);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(l));
            let x = t.last(q);
            t.tap(l, false);
            t.has(l, "Hexproof");
            t.pt(l, 3, 3);
        }
        "Ajani's Last Stand" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            t.check(t.last(x), Graveyard);
            let q = t.tokens("Avatar", 1);
        }
        "Alicia Masters, Skilled Sculptor" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Bonesplitter", Hand);
            t.free(q);
            t.phase(A, Step::BeginCombat);
            let q = t.tokens("Treasure", 1);
        }
        "Alistair, the Brigadier" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            let q = t.tokens("Soldier", 1);
            let p = t.pow(x);
            t.group(&[x]);
            assert!(t.pow(x) > p);
        }
        "All-Out Assault" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.has(y, "Deathtouch");
            t.group(&[y]);
            t.tap(y, false);
            t.phase(A, Step::Main2);
            t.group(&[y]);
        }
        "Aloy, Savior of Meridian" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Ornithopter", Battlefield);
            let u = t.add(db, A, "Memnite", Library);
            t.group(&[y]);
            t.check(t.last(u), Battlefield);
        }
        "Ambassador of Evendo" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Hand);
            t.land(f);
            assert!(t
                .g
                .player(A)
                .library
                .iter()
                .any(|&i| !t.g.perpetual_effects_on(i).is_empty()));
        }
        "Amplifire" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Rumbling Baloth", Library);
            t.up();
            t.pt(x, 8, 8);
        }
        "Amy Pond" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Ancestral Vision", Hand);
            t.act(y);
            t.check(t.last(y), Exile);
            t.hit(x);
            assert!(t.va(t.last(y)) < 4);
        }
        "Anafenza, the Foremost" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            t.group(&[x, y]);
            assert_eq!(t.va(y), 1);
        }
        "Ant-Man, Reformed Rogue" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.free(q);
            t.has(x, "Trample");
            let q = t.add(db, A, "Wind Drake", Hand);
            t.free(q);
            t.hit(x);
            assert_eq!(t.hand(A), 1);
        }
        "Antique Collector" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            t.check(t.last(y), Library);
            let q = t.tokens("Clue", 1);
        }
        "Ao, the Dawn Sky" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.count = Some(1);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert_eq!(t.va(y), 2);
        }
        "Appa, Loyal Sky Bison" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            t.count = Some(0);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.has(y, "Flying");
            t.next();
            t.count = Some(1);
            t.group(&[x]);
            t.check(t.last(y), Exile);
        }
        "Aragorn, Company Leader" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let u = t.add(db, A, "Birthday Escape", Hand);
            t.prefer = "Runeclaw Bear";
            t.aim = O(y);
            t.cast(u);
            assert_eq!(t.va(x), 1);
            assert_eq!(t.va(y), 1);
        }
        "Arahbo, Roar of the World" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Savannah Lions", Battlefield);
            t.aim = O(y);
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.pow(y), 5);
            t.group(&[y]);
            assert_eq!(t.pow(y), 10);
            t.has(y, "Trample");
        }
        "Arashin War Beast" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            t.block(z, x);
            t.phase(A, Step::Main2);
            assert!(t.g.battlefield.iter().any(|&i| t.g.is_face_down(i)));
        }
        "Arcane Amphisbaena" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Jace", 1);
            assert_eq!(t.va(q[0]), 2);
        }
        "Archangel of Wrath" => {
            let q = t.add(db, A, n, Hand);
            t.kick(q);
            let x = t.last(q);
            assert_eq!(t.hp(A), 42);
            assert_eq!(t.hp(B), 38);
        }
        "Archnemesis" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, P(B));
            let x = t.last(q);
            t.group(&[y]);
            assert_eq!(t.hp(A), 42);
            assert_eq!(t.hp(B), 38);
            assert_eq!(t.hand(A), 1);
        }
        "Armed with Proof" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Clue", 2);
        }
        "Armored Skyhunter" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Bonesplitter", Library);
            t.group(&[x]);
            t.check(t.last(y), Battlefield);
            assert!(t.g.obj(t.last(y)).attached_to == Some(x));
        }
        "Artisan of Forms" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            let q = t.add(db, A, "Giant Growth", Hand);
            t.spell(q, O(x));
            t.pt(x, 7, 7);
        }
        "Ashling, Flame Dancer" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Forest", Hand);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.hand(A), 1);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::Discarded { .. })));
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.hp(B), 34);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.g.player(A).pool.total(), 4);
        }
        "Ashling, the Limitless" => {
            let y = t.add(db, A, "Air Elemental", Battlefield);
            let x = t.add(db, A, n, Battlefield);
            let u = t.add(db, A, "Bloodthrone Vampire", Battlefield);
            t.prefer = "Air Elemental";
            t.act(u);
            t.check(t.last(y), Graveyard);
            assert_eq!(t.all_tokens(A).len(), 1);
            t.has(t.all_tokens(A)[0], "Haste");
            t.yes = false;
            t.end();
            assert_eq!(t.all_tokens(A).len(), 0);
        }
        "Aspiring Champion" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            t.hit(x);
            t.check(t.last(x), Graveyard);
            t.check(t.last(y), Battlefield);
        }
        "Assembled Alphas" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            t.block(z, x);
            assert_eq!(t.hp(B), 37);
            assert_eq!(t.g.obj(z).damage, 3);
        }
        "Assimilation Aegis" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(z);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Exile);
            t.equip(x, y);
            t.pt(y, 4, 4);
        }
        "Astarion, the Decadent" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.count = Some(0);
            t.end();
            assert_eq!(t.hp(B), 36);
        }
        "At Knifepoint" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            let q = t.tokens("Mercenary", 1);
        }
        "Athreos, God of Passage" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.yes = false;
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            t.check(t.last(y), Hand);
        }
        "Athreos, Shroud-Veiled" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            t.end();
            assert_eq!(t.va(z), 1);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(z));
            let y = t.find(A, "Rumbling Baloth");
        }
        "Atraxa, Grand Unifier" => {
            let y = t.add(db, A, "Rumbling Baloth", Library);
            let u = t.add(db, A, "Shock", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Hand);
            t.check(t.last(u), Hand);
            assert_eq!(t.hand(A), 3);
        }
        "Auntie Ool, Cursewretch" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let v = t.add(db, A, "Scar", Hand);
            t.spell(v, O(y));
            assert_eq!(t.hand(A), 1);
            let v = t.add(db, A, "Scar", Hand);
            t.spell(v, O(z));
            assert_eq!(t.hp(B), 39);
        }
        "Auriok Survivors" => {
            let y = t.add(db, A, "Bonesplitter", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Battlefield);
            assert_eq!(t.pow(x), 6);
            assert!(t.g.obj(t.last(y)).attached_to == Some(x));
        }
        "Avacyn, Angel of Horror" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            t.end();
            t.check(t.last(y), Battlefield);
        }
        "Avalanche of Sector 7" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Bonesplitter", Battlefield);
            let z = t.add(db, B, "Runeclaw Bear", Battlefield);
            t.phase(B, Step::Main1);
            t.equip(y, z);
            assert_eq!(t.hp(B), 39);
        }
        "Avarice Amulet" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.equip(x, y);
            t.up();
            assert_eq!(t.hand(A), 1);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            assert!(t.g.obj(x).controller == B);
        }
        "Avatar Destiny" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let u = t.add(db, A, "Rumbling Baloth", Library);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            t.check(t.last(x), Hand);
            t.check(t.last(u), Battlefield);
        }
        "Avatar Kyoshi, Earthbender" => {
            let x = t.add(db, A, n, Battlefield);
            t.phase(A, Step::BeginCombat);
            assert!(t
                .g
                .battlefield
                .iter()
                .any(|&i| t.va(i) == 8 && !t.g.obj(i).tapped));
        }
        "Aven Courier" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[y.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 1);
            t.g.refresh();
            t.aim = O(x);
            t.group(&[x]);
            assert_eq!(t.va(x), 1);
        }
        "Aven Interrupter" => {
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            t.submit(Action::cast(y, vec![]));
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
        }
        "Ayula, Queen Among Bears" => {
            let x = t.add(db, A, n, Battlefield);
            t.count = Some(0);
            t.aim = O(x);
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.free(q);
            assert_eq!(t.va(x), 2);
        }
        "Azra Oddsmaker" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Forest", Hand);
            t.hit(x);
            assert_eq!(t.hand(A), 2);
            t.check(t.last(y), Graveyard);
        }
        "Azula, Cunning Usurper" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Exile);
            t.check(t.last(y), Exile);
            assert!(t.can(t.last(z)));
            assert!(t.can(t.last(y)));
        }
        "Azure Beastbinder" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            t.pt(z, 2, 2);
        }
        "Badgermole Cub" => {
            let f = t.add(db, A, "Forest", Battlefield);
            t.aim = O(f);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.pt(f, 1, 1);
            t.mana(f);
            assert_eq!(t.g.player(A).pool.total(), 2);
        }
        "Bakersbane Duo" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Food", 1);
            let p = t.pow(x);
            let q = t.add(db, A, "Rumbling Baloth", Hand);
            t.free(q);
            assert!(t.pow(x) == p + 1);
        }
        "Balduvian Fallen" => {
            let x = t.add(db, A, n, Battlefield);
            t.g.players[0].life = 40;
            let p = t.pow(x);
            t.up();
            assert_eq!(t.va(x), 1);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::CumulativeUpkeepPaid { .. })));
            assert_eq!(t.pow(x),p+1);t.phase(B,Step::Main1);assert_eq!(t.pow(x),p);
        }
        "Balemurk Leech" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Glorious Anthem", Hand);
            t.cast(y);
            assert_eq!(t.hp(B), 39);
        }
        "Balthier and Fran" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Smuggler's Copter", Battlefield);
            t.act(y);
            t.group(&[y]);
            t.group(&[y]);
            assert!(t.g.turn == 5);
        }
        "Bank Job" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            t.up();
            t.check(t.last(y), Exile);
            t.phase(A, Step::Main1);
            assert!(t.can(t.last(y)));
            t.end();
            t.check(t.last(y), Graveyard);
            let q = t.tokens("Treasure", 1);
        }
        "Baral, Chief of Compliance" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            t.submit(Action::cast(y, vec![]));
            let v = t.last(y);
            let q = t.add(db, A, "Counterspell", Hand);
            t.spell(q, O(v));
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::Countered { .. })));
            assert!(t.events.iter().any(|e| matches!(e, Event::Drew { .. })));
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::Discarded { .. })));
        }
        "Barbarian Outcast" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(x), Graveyard);
        }
        "Barbed Foliage" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.enemy(z);
            assert_eq!(t.g.obj(z).damage, 1);
        }
        "Barbflare Gremlin" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Battlefield);
            t.group(&[x]);
            t.mana(f);
            assert_eq!(t.g.player(A).pool.total(), 2);
            assert_eq!(t.hp(A), 39);
        }
        "Bark-Knuckle Boxer" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Rumbling Baloth", Hand);
            t.free(q);
            t.has(x, "Indestructible");
        }
        "Barret, Avalanche Leader" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Bonesplitter", Hand);
            t.cast(q);
            let a = t.last(q);
            let q = t.tokens("Rebel", 1);
            t.phase(A, Step::BeginCombat);
            assert!(t.g.obj(a).attached_to.is_some());
        }
        "Barrowgoyf" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Forest", Graveyard);
            let u = t.add(db, A, "Runeclaw Bear", Library);
            t.hit(x);
            t.check(t.last(u), Hand);
        }
        "Bast, Panther Goddess" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let d = t.add(db, A, "Wind Drake", Battlefield);
            t.aim = O(y);
            t.group(&[y]);
            assert_eq!(t.pow(y), 5);
        }
        "Battering Ram" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Wall of Stone", Battlefield);
            t.group(&[x]);
            t.has(x, "Banding");
            t.block(z, x);
            t.phase(A, Step::Main2);
            t.check(t.last(z), Graveyard);
        }
        "Battery Bearer" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Meteor Golem", Hand);
            t.cast(y);
            assert_eq!(t.hand(A), 1);
        }
        "Battle of Wits" => {
            let x = t.add(db, A, n, Battlefield);
            t.phase(B, Step::Main1);
            t.until(|g| matches!(g.pending(), Decision::GameOver { .. }));
            assert!(t.events.iter().any(|e| matches!(e, Event::GameOver { .. })));
        }
        "Beamsplitter Mage" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Giant Growth", Hand);
            t.spell(q, O(x));
            assert_eq!(t.pow(y), 5);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::SpellCopied { .. })));
        }
        "Beckett Mariner, Impetuous Ensign" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            assert_eq!(t.va(x), 1);
            t.next();
            t.group(&[x]);
            assert_eq!(t.va(x), 2);
            t.next();
            t.group(&[x]);
            assert_eq!(t.va(x), 0);
            assert_eq!(t.hp(B), 34);
        }
        "Beifong's Bounty Hunters" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let f = t.add(db, A, "Forest", Battlefield);
            t.aim = O(f);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            t.pt(f, 2, 2);
        }
        "Belladonna Took" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Raise the Alarm", Hand);
            t.cast(y);
            assert_eq!(t.hp(A), 41);
            assert_eq!(t.hand(A), 1);
            let y = t.add(db, A, "Raise the Alarm", Hand);
            t.cast(y);
            assert_eq!(t.va(x), 1);
        }
        "Bewitching Leechcraft" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            t.tap(y, true);
            t.next();
            t.tap(y, true);
        }
        "Bioessence Hydra" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Jace Beleren", Hand);
            t.cast(y);
            assert_eq!(t.va(x), 3);
        }
        "Bitter Chill" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            t.tap(y, true);
            t.next();
            t.tap(y, true);
            let y = t.add(db, A, "Disenchant", Hand);
            t.spell(y, O(x));
            assert!(t.events.iter().any(|e| matches!(e, Event::Drew { .. })));
        }
        "Black Vise" => {
            for _ in 0..6 {
                t.add(db, B, F, Hand);
            }
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.phase(B, Step::Main1);
            assert_eq!(t.hp(B), 38);
        }
        "Blight Titan" => {
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Graveyard);
            let q = t.tokens("Incubator", 1);
            t.ctr(q[0], 1);
            t.next();let y=t.add(db,A,BEAR,Library);t.group(&[x]);t.check(t.last(y),Graveyard);assert_eq!(t.tokens("Incubator",2).len(),2);
        }
        "Blighted Burgeoning" => {
            let f = t.add(db, A, "Forest", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(f));
            let x = t.last(q);
            let q = t.tokens("Incubator", 1);
            t.ctr(q[0], 2);
            t.mana(f);
            assert_eq!(t.g.player(A).pool.total(), 2);
        }
        "Blim, Comedic Genius" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Runeclaw Bear", Hand);
            t.aim = O(y);
            t.hit(x);
            assert!(t.g.obj(y).controller == B);
            t.check(t.last(z), Graveyard);
        }
        "Blood Operative" => {
            let y = t.add(db, B, "Runeclaw Bear", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            let u = t.add(db, A, "Consider", Hand);
            t.cast(u);
            t.check(t.last(x), Hand);
            assert_eq!(t.hp(A), 37);
        }
        "Blooming Cactusfolk" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            t.end();
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
        }
        "Bog Serpent" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(x), Graveyard);
        }
        "Boggart Mischief" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Goblin", 2);
            let z = q[0];
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(z));
            assert_eq!(t.hp(B), 39);
            assert_eq!(t.hp(A), 41);
        }
        "Bola Slinger" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(y), 1);
            t.aim = O(z);
            t.group(&[y]);
            t.tap(z, true);
        }
        "Bold Plagiarist" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Runeclaw Bear", Battlefield);
            let y = t.add(db, B, "Snakeskin Veil", Hand);
            t.phase(B, Step::Main1);
            t.spell(y, O(z));
            assert_eq!(t.va(z), 1);
            assert_eq!(t.va(x), 1);
        }
        "Boreas Charger" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::LibrarySearched { .. })));
            assert!(t.events.iter().any(|e| matches!(e, Event::Shuffled { .. })));
            assert!(t
                .g
                .battlefield
                .iter()
                .any(|&i| t.name(i) == W && t.g.obj(i).tapped));
        }
        "Boros Battleshaper" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(y);
            t.until(|g| matches!(g.pending(), Decision::PickTargets { .. }));
            t.submit(Action::PickTargets {
                targets: vec![O(y)],
            });
            t.aim = O(z);
            t.phase(A, Step::BeginCombat);
            t.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
            assert!(t
                .g
                .clone()
                .submit(A, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
        }
        "Bram, Baguette Brawler" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Food", 1);
            let z = q[0];
            let p = t.pow(x);
            t.equip(z, x);
            assert_eq!(t.pow(x), p + 1);
        }
        "Bramble Sovereign" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.free(q);
            let q = t.tokens("Bear", 1);
        }
        "Breaching Dragonstorm" => {
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Battlefield);
            let u = t.add(db, A, "Shivan Dragon", Hand);
            t.cast(u);
            t.check(t.last(x), Hand);
        }
        "Breeches, the Blastmaker" => {
            let x = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Bonesplitter", Battlefield);
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.check(t.last(a), Graveyard);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::CoinFlipped { .. })));
        }
        "Brooding Saurian" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, A, "Act of Treason", Hand);
            t.spell(y, O(z));
            assert!(t.g.obj(t.last(z)).controller == A);
            t.end();
            assert!(t.g.obj(t.last(z)).controller == B);
        }
        "Bumi, Eclectic Earthbender" => {
            let f = t.add(db, A, "Forest", Battlefield);
            t.aim = O(f);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.pt(f, 1, 1);
            t.next();
            t.group(&[x]);
            t.pt(f, 3, 3);
        }
        "Bumi, King of Three Trials" => {
            let y = t.add(db, A, "Environmental Sciences", Graveyard);
            t.count = Some(0);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(x), 3);
        }
        "Burning-Tree Shaman" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let a = t.add(db, A, "Bonesplitter", Battlefield);
            t.equip(a, y);
            assert_eq!(t.hp(A), 39);
        }
        "Byway Barterer" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            let q = t.add(db, A, "Rumbling Baloth", Hand);
            t.free(q);
            t.check(t.last(y), Graveyard);
            assert_eq!(t.hand(A), 2);
        }
        "C.A.M.P." => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.equip(x, f);
            t.aim = O(y);
            t.mana(f);
            assert_eq!(t.va(y), 1);
            let q = t.tokens("Junk", 1);
        }
        "Cackling Observer" => {
            let z = t.add(db, B, "Rumbling Baloth", Hand);
            let y = t.add(db, B, "Runeclaw Bear", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Exile);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            t.check(t.last(y), Hand);
        }
        "Cadric, Soul Kindler" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Isamaru, Hound of Konda", Hand);
            t.cast(y);
            let q = t.tokens("Dog", 1);
            t.has(q[0], "Haste");
            t.end();
            assert_eq!(t.all_tokens(A).len(), 0);
        }
        "Capricious Hellraiser" => {
            let y = t.add(db, A, "Shock", Graveyard);
            let z = t.add(db, A, "Forest", Graveyard);
            let u = t.add(db, A, "Runeclaw Bear", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
            t.check(t.last(z), Exile);
            t.check(t.last(u), Exile);
            assert_eq!(t.hp(B), 38);
        }
        "Captain's Hook" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let d = t.add(db, A, "Wind Drake", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.equip(x, y);
            assert_eq!(t.pow(y), 4);
            t.has(y, "Menace");
            assert!(t.kind(y, "Pirate"));
            t.equip(x, d);
            t.check(t.last(y), Graveyard);
        }
        "Captive Audience" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.g.obj(x).controller == B);
            t.phase(B, Step::Main1);
            assert_eq!(t.hp(B), 4);
            t.next();
            t.phase(B, Step::Main1);
            assert_eq!(t.hand(B), 1);
            t.next();
            t.phase(B, Step::Main1);
            let q = t.tokens("Zombie", 5);
        }
        "Carry Away" => {
            let z = t.add(db, B, "Bonesplitter", Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Battlefield);
            t.phase(B, Step::Main1);
            t.equip(z, y);
            t.phase(A, Step::Main1);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(z));
            let x = t.last(q);
            assert!(t.g.obj(z).attached_to.is_none());
            assert!(t.g.obj(z).controller == A);
        }
        "Case File Auditor" => {
            let y = t.add(db, A, "Glorious Anthem", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Hand);
        }
        "Casey & Raph, Hotheads" => {
            t.count = Some(1);
            t.aim = P(A);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Treasure", 2);
        }
        "Caustic Bronco" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            t.group(&[x]);
            t.check(t.last(y), Hand);
            assert_eq!(t.hp(A), 38);
        }
        "Cavalier of Gales" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hand(A), 1);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            t.check(t.last(x), Library);
            assert!(t.events.iter().any(|e| matches!(e, Event::Shuffled { .. })));
        }
        "Ceaseless Searblades" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Flamekin Brawler", Battlefield);
            let p = t.pow(x);
            t.act(y);
            assert!(t.pow(x) == p + 1);
        }
        "Celeborn the Wise" => {
            let x = t.add(db, A, n, Battlefield);
            let l = t.add(db, A, "Llanowar Elves", Battlefield);
            let p = t.pow(x);
            t.group(&[l]);
            assert!(t.pow(x) == p + 1);
        }
        "Celebr-8000" => {
            let x = t.add(db, A, n, Battlefield);
            t.phase(A, Step::BeginCombat);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::DiceBatch { .. })));
            let dice=t.events.iter().find_map(|e|if let Event::DiceBatch{results,..}=e{Some(results.clone())}else{None}).unwrap();assert_eq!(dice.len(),2);for &d in &dice {if d>1{t.has(x,["","","Menace","Vigilance","Lifelink","Flying","Indestructible"][d as usize]);}}assert_eq!(t.kw(x,"DoubleStrike"),dice[0]==dice[1]);t.phase(B,Step::Main1);assert!(!t.kw(x,"DoubleStrike"));
        }
        "Cemetery Puca" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            t.pt(x, 4, 4);
        }
        "Ceta Sanctuary" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Raging Goblin", Battlefield);
            let l = t.add(db, A, "Llanowar Elves", Battlefield);
            t.up();
            assert_eq!(t.hand(A), 1);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::Discarded { .. })));
        }
        "Chance-Met Elves" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Opt", Hand);
            t.free(q);
            let q = t.add(db, A, "Opt", Hand);
            t.free(q);
            assert_eq!(t.va(x), 1);
        }
        "Chancellor of the Forge" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Goblin", 2);
        }
        "Chaos Channeler" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::DiceRolled { .. })));
            t.phase(A, Step::Main2);
            assert!(t.g.player(A).exile.iter().any(|&i| t.can(i)));
        }
        "Chaos Lord" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            assert!(t.g.obj(x).controller == B);
        }
        "Charging Cinderhorn" => {
            let x = t.add(db, A, n, Battlefield);
            t.end();
            assert_eq!(t.va(x), 1);
            assert_eq!(t.hp(A), 39);
            t.phase(B, Step::End);
            assert_eq!(t.va(x), 2);
            assert_eq!(t.hp(B), 38);
        }
        "Cheering Fanatic" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            t.prefer = "Runeclaw Bear";
            t.hit(x);
            let p = t.spell_mana();
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.free(q);
            assert!(t.spell_mana() == p + 1);
        }
        "Cherished Hatchling" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, A, "Colossal Dreadmaw", Hand);
            t.phase(A, Step::BeginCombat);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            t.aim = O(z);
            t.cast(y);
            assert!(t.events.iter().any(|e| matches!(e, Event::Fought { .. })));
            t.check(t.last(z), Graveyard);
        }
        "Chevill, Bane of Monsters" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.up();
            assert_eq!(t.va(z), 1);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(z));
            assert_eq!(t.hp(A), 43);
            assert_eq!(t.hand(A), 1);
        }
        "Chief Magistrate of Mercadia" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::BecameMonarch { .. })));
            t.up();
            let q = t.tokens("Goblin", 2);
        }
        "Chimil, the Inner Sun" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            t.end();
            t.check(t.last(y), Battlefield);
        }
        "Chiss-Goria, Forge Tyrant" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Memnite", Library);
            t.hit(x);
            t.check(t.last(y), Exile);
            assert!(t.can(t.last(y)));
            assert!(t.amount(A, Exile) == 5);
        }
        "Chittering Doom" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Contact Other Plane", Hand);
            t.cast(y);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::DiceRolled { .. })));
            let q = t.tokens("Squirrel", 1);
        }
        "Choco, Seeker of Paradise" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Hand);
            let p = t.pow(x);
            t.land(f);
            assert!(t.pow(x) == p + 1);
            t.group(&[x]);
            assert_eq!(t.hand(A), 1);
        }
        "Chong and Lily, Nomads" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Journey test Saga", Battlefield);
            t.aim = O(y);
            t.count = Some(0);
            t.group(&[x]);
            assert_eq!(t.va(y), 1);
        }
        "Chrome Host Seedshark" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Divination", Hand);
            t.free(q);
            let q = t.tokens("Incubator", 1);
            t.ctr(q[0], 3);
        }
        "City in a Bottle" => {
            let y = t.add(db, A, "Juzám Djinn", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Graveyard);
            let y = t.add(db, A, "Juzám Djinn", Hand);
            assert!(!t.can(y));
        }
        "Clandestine Meddler" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.has(y, "Menace");
            t.group(&[y]);
            assert!(t.events.iter().any(|e| matches!(e, Event::Scried { .. })));
        }
        "Clavileño, First of the Blessed" => {
            let x = t.add(db, A, n, Battlefield);
            t.aim = O(x);
            t.group(&[x]);
            assert!(t.kind(x, "Demon"));
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert_eq!(t.hand(A), 1);
            let q = t.tokens("Demon", 1);
            t.tap(q[0], true);
        }
        "Clay Champion" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(x), 3);
            assert_eq!(t.va(y), 1);
        }
        "Cloudform" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let y = t.g.obj(x).attached_to.unwrap();
            assert!(t.g.is_face_down(y));
            t.has(y, "Flying");
            t.has(y, "Hexproof");
        }
        "Cloven Casting" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Lightning Helix", Hand);
            t.spell(y, P(B));
            assert_eq!(t.hp(B), 34);
            assert_eq!(t.hp(A), 46);
        }
        "Clown Car" => {
            let y = t.add(db, A, n, Hand);
            t.cast_x(y, 5);
            assert!(t.va(t.last(y)) + i32::try_from(t.all_tokens(A).len()).unwrap() == 5);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::DiceBatch { .. })));
        }
        "Coalition Construct" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, A, "Runeclaw Bear", Hand);
            t.prefer = "Bear";
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.pt(y, 3, 3);
            assert!(!t.g.perpetual_effects_on(t.last(z)).is_empty());
        }
        "Coercive Portal" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.up();
            t.check(t.last(x), Graveyard);
            t.check(t.last(y), Graveyard);
        }
        "Cogwork Progenitor" => {
            let x = t.add(db, A, n, Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            let y = t.add(db, A, "Bonesplitter", Library);
            t.prefer = "Memnite";
            t.end();
            t.check(t.last(m), Exile);
            t.check(t.last(y), Hand);
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
        }
        "Colfenor's Plans" => {
            let y = t.add(db, A, "Memnite", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
            t.next();
            assert!(t.can(t.last(y)));
            assert!(t.amount(A, Exile) == 7);
        }
        "Colonel Autumn" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.prefer = "Runeclaw Bear";
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Graveyard);
            assert_eq!(t.va(x), 1);
        }
        "Composer of Spring" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Hand);
            let y = t.add(db, A, "Glorious Anthem", Hand);
            t.cast(y);
            t.check(t.last(f), Battlefield);
            t.tap(t.last(f), true);
        }
        "Conclave Sledge-Captain" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(y), 3);
            t.group(&[y]);
            t.phase(A, Step::Main2);
            assert_eq!(t.va(y), 18);
        }
        "Concord with the Kami" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[y.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 1);
            t.g.refresh();
            t.count = Some(0);
            t.end();
            assert_eq!(t.va(y), 2);
            t.next();let e=t.add(db,A,AX,Battlefield);t.equip(e,y);t.count=Some(2);t.end();t.token("Spirit",1,1);
        }
        "Conjured Currency" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            t.up();
            assert!(t.g.obj(x).controller == B);
            assert!(t.g.obj(z).controller == A);
        }
        "Contagion Dispenser" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[y.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 1);
            t.g.refresh();
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(y), 2);
            assert_eq!(t.hand(A), 1);
        }
        "Conundrum Sphinx" => {
            let x = t.add(db, A, n, Battlefield);
            t.prefer = "Forest";
            t.group(&[x]);
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.hand(B), 1);
        }
        "Converter Beast" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Incubator", 1);
            t.ctr(q[0], 5);
        }
        "Copy Catchers" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Consider", Hand);
            t.cast(y);
            assert_eq!(t.all_tokens(A).len(), 1);
        }
        "Cosi's Trickster" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Evolving Wilds", Battlefield);
            t.phase(B, Step::Main1);
            t.act(y);
            assert_eq!(t.va(x), 1);
        }
        "Court of Ardenvale" => {
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.up();
            t.check(t.last(y), Battlefield);
        }
        "Court of Bounty" => {
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            t.prefer = "Runeclaw Bear";
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.up();
            t.check(t.last(y), Battlefield);
        }
        "Court of Garenbrig" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.up();
            assert_eq!(t.va(y), 4);
        }
        "Court of Grace" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.up();
            let q = t.tokens("Angel", 1);
        }
        "Covetous Dragon" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(x), Graveyard);
        }
        "Crackling Spellslinger" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.hp(B), 36);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::SpellCopied { .. })));
        }
        "Creepy Puppeteer" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.group(&[x, y]);
            t.pt(y, 4, 3);
        }
        "Crypt Cobra" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert!(t.g.player(B).counters.values().sum::<i32>() == 1);
        }
        "Cryptic Pursuit" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Shock", Library);
            let q = t.add(db, A, "Opt", Hand);
            t.free(q);
            let v = t.last(y);
            assert!(t.g.is_face_down(v));
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(v));
            t.check(t.last(y), Exile);
            assert!(t.can(t.last(y)));
        }
        "Cryptoplasm" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            t.up();
            t.pt(x, 4, 4);
        }
        "Crystalline Resonance" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, A, "Forgotten Cave", Hand);
            t.aim = O(z);
            t.act(y);
            t.pt(x, 4, 4);
        }
        "Cult Healer" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Glorious Anthem", Hand);
            t.cast(y);
            t.has(x, "Lifelink");
        }
        "Current Curriculum" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            t.group(&[y, m]);
            t.end();
            let v = t.find(A, "Stonybrook Schoolmaster");
            t.tap(v, true);
        }
        "Curse of Chaos" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, A, "Runeclaw Bear", Hand);
            let q = t.add(db, A, n, Hand);
            t.spell(q, P(B));
            let x = t.last(q);
            t.group(&[y]);
            t.check(t.last(z), Graveyard);
            assert!(t.events.iter().any(|e| matches!(e, Event::Drew { .. })));
        }
        "Curse of Echoes" => {
            let q = t.add(db, A, n, Hand);
            t.spell(q, P(A));
            let x = t.last(q);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::SpellCopied { .. })));
        }
        "Curse of Shaken Faith" => {
            let q = t.add(db, A, n, Hand);
            t.spell(q, P(A));
            let x = t.last(q);
            t.next();
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.hp(A), 40);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.hp(A), 38);
        }
        "Curse of Silence" => {
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            t.prefer = "Runeclaw Bear";
            let q = t.add(db, A, n, Hand);
            t.spell(q, P(A));
            let x = t.last(q);
            t.cast(y);
            t.check(t.last(x), Graveyard);
            assert_eq!(t.hand(A), 1);
        }
        "Cyberdrive Awakener" => {
            let a = t.add(db, A, "Bonesplitter", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.pt(a, 4, 4);
        }
        "Cybership" => {
            let x = t.add(db, A, n, Battlefield);
            let r = t.add(db, A, "Rumbling Baloth", Battlefield);
            t.act(x);
            t.hit(x);
            assert!(
                t.g.battlefield
                    .iter()
                    .filter(|&&i| t.g.is_face_down(i))
                    .count()
                    == 2
            );
        }
        "Cyclone" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.up();
            assert_eq!(t.va(x), 1);
            assert_eq!(t.hp(A), 39);
            assert_eq!(t.hp(B), 39);
            assert_eq!(t.g.obj(y).damage, 1);
        }
        "Dai Li Agents" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.next();
            t.group(&[x]);
            assert_eq!(t.hp(A), 41);
            assert_eq!(t.hp(B), 39);
        }
        "Dalkovan Outrider" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            t.group(&[x]);
            t.end();
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
        }
        "Damia, Sage of Stone" => {
            let x = t.add(db, A, n, Battlefield);
            t.next();
            assert_eq!(t.hand(A), 7);
            assert_eq!(t.lib(A), 23);
        }
        "Dandân" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(x), Graveyard);
        }
        "Darigaaz's Whelp" => {
            let y = t.add(db, A, "Shivan Dragon", Library);
            let q = t.add(db, A, n, Hand);
            t.kick(q);
            let x = t.last(q);
            t.check(t.last(y), Hand);
            assert!(!t.g.perpetual_effects_on(t.last(x)).is_empty());
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
        }
        "Darigaaz, the Igniter" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Shock", Hand);
            t.hit(x);
            assert_eq!(t.hp(B), 33);
            assert!(t.events.iter().any(|e| matches!(e, Event::Revealed { .. })));
        }
        "Daring Thief" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            t.aim = O(x);
            t.up();
            assert!(t.g.obj(x).controller == B);
            assert!(t.g.obj(z).controller == A);
        }
        "Darkstar Banisher" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Exile);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            t.check(t.last(y), Hand);
        }
        "Darksteel Reactor" => {
            let x = t.add(db, A, n, Battlefield);
            for k in 1..20 {
                t.up();
                t.ctr(x, k)
            }
            t.phase(B, Step::Main1);
            t.until(|g| matches!(g.pending(), Decision::GameOver { .. }));
            assert!(t.events.iter().any(|e| matches!(e, Event::GameOver { .. })));
        }
        "Dashing Bloodsucker" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Glorious Anthem", Hand);
            t.cast(y);
            t.has(x, "Lifelink");
        }
        "Data, Exploring Humanity" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let u = t.add(db, A, "Forest", Library);
            let v = t.add(db, A, "Forest", Library);
            let q = t.add(db, A, "Divination", Hand);
            t.free(q);
            t.check(t.last(y), Battlefield);
        }
        "Dawnbreak Reclaimer" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            let z = t.add(db, B, "Rumbling Baloth", Graveyard);
            t.end();
            t.check(t.last(y), Battlefield);
            t.check(t.last(z), Battlefield);
        }
        "Dawnhand Eulogist" => {
            let y = t.add(db, A, "Llanowar Elves", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Graveyard);
            assert_eq!(t.lib(A), 28);
            assert_eq!(t.hp(B), 38);
            assert_eq!(t.hp(A), 42);
        }
        "Dazzling Flameweaver" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert!(t.g.player(A).exile.len() == 1);
        }
        "Deathmist Raptor" => {
            let x = t.add(db, A, n, Graveyard);
            let y = t.add(db, A, "Willbender", Hand);
            t.flip(y);
            t.check(t.last(x), Battlefield);
        }
        "Deceiver of Form" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, A, "Rumbling Baloth", Library);
            t.phase(A, Step::BeginCombat);
            t.pt(y, 4, 4);
        }
        "Decree of Silence" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Memnite", Hand);
            let z = t.add(db, B, "Memnite", Hand);
            let v = t.add(db, B, "Memnite", Hand);
            t.phase(B, Step::Main1);
            t.cast(y);
            assert_eq!(t.va(x), 1);
            t.cast(z);
            assert_eq!(t.va(x), 2);
            t.cast(v);
            t.check(t.last(x), Graveyard);
            t.check(t.last(y), Graveyard);
            t.check(t.last(z), Graveyard);
            t.check(t.last(v), Graveyard);
        }
        "Deep-Sea Kraken" => {
            let x = t.add(db, A, n, Hand);
            t.act(x);
            t.check(t.last(x), Exile);
            let y = t.add(db, B, "Memnite", Hand);
            t.phase(B, Step::Main1);
            t.cast(y);
            assert!(t.va(t.last(x)) == 8);
        }
        "Deepmuck Desperado" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.lib(B), 27);
        }
        "Dega Sanctuary" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Raging Goblin", Battlefield);
            let z = t.add(db, A, "Walking Corpse", Battlefield);
            t.up();
            assert_eq!(t.hp(A), 44);
        }
        "Denry Klin, Editor in Chief" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(x), 1);
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.cast(q);
            let b = t.last(q);
            assert_eq!(t.va(b), 1);
        }
        "Denzilore Fatehold" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Opt", Hand);
            t.free(q);
            assert_eq!(t.va(y), 1);
            assert_eq!(t.va(x), 1);
        }
        "Depala, Pilot Exemplar" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Smuggler's Copter", Library);
            t.count = Some(1);
            t.group(&[x]);
            t.check(t.last(y), Hand);
        }
        "Desdemona, Freedom's Edge" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            let u = t.add(db, A, "Forest", Graveyard);
            let v = t.add(db, A, "Forest", Graveyard);
            t.hit(x);
            assert!(t.can(t.last(y)));
        }
        "Desmond Miles" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert!(t.events.iter().any(|e| matches!(e, Event::Scried { .. })));
        }
        "Dictate of Karametra" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Battlefield);
            t.mana(f);
            assert_eq!(t.g.player(A).pool.total(), 2);
        }
        "Dimir Strandcatcher" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            assert!(t.events.iter().any(|e| matches!(e, Event::Scried { .. })));
            t.phase(A, Step::Main2);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.end();
            assert_eq!(t.hand(A), 1);
        }
        "Dinosaur Egg" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Memnite", Library);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            t.check(t.last(y), Battlefield);
        }
        "Disciple of Caelus Nin" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.g.phased_out_of(A).len() >= 19);
        }
        "Distended Mindbender" => {
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            let z = t.add(db, B, "Rumbling Baloth", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Graveyard);
            t.check(t.last(z), Graveyard);
        }
        "Diviner's Wand" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Prodigal Sorcerer", Hand);
            t.cast(y);
            let y = t.last(y);
            assert!(t.g.obj(x).attached_to == Some(y));
            let q = t.add(db, A, "Opt", Hand);
            t.free(q);
            t.has(y, "Flying");
            assert_eq!(t.pow(y), 2);
            t.phase(B,Step::Main1);assert_eq!(t.pow(y),1);assert!(!t.kw(y,"Flying"));
        }
        "Djeru, With Eyes Open" => {
            let y = t.add(db, A, "Jace Beleren", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Hand);
            assert!(t.events.iter().any(|e| matches!(e, Event::Shuffled { .. })));
        }
        "Dockworker Drone" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(x), 1);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert_eq!(t.va(y), 1);
        }
        "Don & Raph, Hard Science" => {
            let x = t.add(db, A, n, Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            t.hit(x);
            let p = t.spell_mana();
            let q = t.add(db, A, "Divination", Hand);
            t.free(q);
            assert!(t.spell_mana() == p + 2);
        }
        "Donal, Herald of Wings" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Wind Drake", Hand);
            t.free(q);
            let q = t.tokens("Spirit", 1);
            t.pt(q[0], 1, 1);
        }
        "Doom's Time Platform" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, A, "Shock", Graveyard);
            t.group(&[y]);
            t.check(t.last(z), Exile);
            assert!(t.va(t.last(z)) == 2);
        }
        "Doran, Besieged by Time" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Birds of Paradise", Battlefield);
            t.group(&[y]);
            t.pt(y, 1, 2);
        }
        "Dragon Appeasement" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let u = t.add(db, A, "Bloodthrone Vampire", Battlefield);
            t.act(u);
            assert_eq!(t.hand(A), 1);
        }
        "Dragonsoul Prodigy" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Feral Deathgorger", Hand);
            let mut a = Action::cast(y, vec![O(x)]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.face = Some(0)
            };
            t.run(a);
            let v = t.find(A, "Feral Deathgorger");
            t.has(v, "Haste");
            t.end();
            t.check(t.last(v), Library);
        }
        "Drana, the Last Bloodchief" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            t.group(&[x]);
            t.check(t.last(y), Battlefield);
            let y = t.last(y);
            assert_eq!(t.va(y), 1);
            assert!(t.kind(y, "Vampire"));
        }
        "Draugr's Helm" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Zombie", 1);
            t.pt(q[0], 4, 4);
            assert!(t.g.obj(x).attached_to == Some(q[0]));
        }
        "Dreadfeast Demon" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.end();
            t.check(t.last(y), Graveyard);
            let q = t.tokens("Demon", 1);
        }
        "Drop of Honey" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let x = t.add(db, A, n, Battlefield);
            t.up();
            t.check(t.last(y), Graveyard);
            t.check(t.last(x), Graveyard);
        }
        "Drought" => {
            let x = t.add(db, A, n, Battlefield);
            t.yes = false;
            t.up();
            t.check(t.last(x), Graveyard);
        }
        "Dual Nature" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.cast(q);
            let b = t.last(q);
            let q = t.tokens("Bear", 1);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(b));
            assert_eq!(t.all_tokens(A).len(), 0);
        }
        "Duelist of the Mind" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert!(t.events.iter().any(|e| matches!(e, Event::Drew { .. })));
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::Discarded { .. })));
            assert_eq!(t.pow(x), 1);
        }
        "Duergar Hedge-Mage" => {
            let a = t.add(db, A, "Bonesplitter", Battlefield);
            let y = t.add(db, A, "Glorious Anthem", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(a), Graveyard);
            t.check(t.last(y), Graveyard);
        }
        "Dungeon Crawler" => {
            let x = t.add(db, A, n, Graveyard);
            for _ in 0..4 {
                let v = t.add(db, A, "Cloister Gargoyle", Hand);
                t.cast(v);
            }
            t.check(t.last(x), Hand);
        }
        "Duplicant" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Exile);
            t.pt(x, 4, 4);
            assert!(t.kind(x, "Beast"));
        }
        "Dwalin, Weaponmaster" => {
            let a = t.add(db, A, "Bonesplitter", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(a), 1);
            t.next();
            t.group(&[x]);
            assert_eq!(t.va(a), 2);
        }
        "Dynamite Diver" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert_eq!(t.hp(B), 39);
        }
        "Earth Kingdom General" => {
            let f = t.add(db, A, "Forest", Battlefield);
            t.aim = O(f);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.pt(f, 2, 2);
            assert_eq!(t.hp(A), 42);
        }
        "Earth-Cult Elemental" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::DiceRolled { .. })));
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::Sacrificed { .. })));
        }
        "Earthbender Ascension" => {
            let f = t.add(db, A, "Forest", Battlefield);
            t.aim = O(f);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.pt(f, 2, 2);
            assert_eq!(t.va(x), 1);
            assert_eq!(t.lib(A), 29);
            assert!(t.events.iter().any(|e| matches!(e, Event::Shuffled { .. })));
        }
        "Edgar, Master Machinist" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Smuggler's Copter", Battlefield);
            let p = t.pow(x);
            t.group(&[x]);
            assert!(t.pow(x) == p + 2);
        }
        "Effluence Devourer" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let x = t.add(db, A, n, Battlefield);
            let u = t.add(db, A, "Bloodthrone Vampire", Battlefield);
            t.act(u);
            t.check(t.last(y), Graveyard);
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
            let y = t.last(y);
            t.act(y);
            t.check(t.last(y), Exile);
            let q = t.tokens("Ooze", 1);
        }
        "Elektra, Femme Fatale" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hp(A), 38);
            t.check(t.last(z), Graveyard);
        }
        "Elrond, Master of Healing" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, "Opt", Hand);
            t.free(q);
            assert_eq!(t.va(y), 1);
            let u = t.add(db, B, "Shock", Hand);
            t.phase(B, Step::Main1);
            t.spell(u, O(y));
            assert_eq!(t.hand(A), 2);
        }
        "Elvish Mariner" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            t.group(&[x]);
            t.tap(z, true);
            assert!(t.events.iter().any(|e| matches!(e, Event::Scried { .. })));
        }
        "Emet-Selch of the Third Seat" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Divination", Graveyard);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.check(t.last(y), Exile);
            assert_eq!(t.hand(A), 2);
        }
        "Emperor Apatzec Intli IV" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let q = t.add(db, A, "Rumbling Baloth", Hand);
            t.cast(q);
            let r = t.last(q);
            assert!(!t.g.perpetual_effects_on(t.last(r)).is_empty());
            t.has(r, "Haste");
            assert_eq!(t.hp(A), 44);
            t.check(t.last(y), Hand);
        }
        "Emperor Crocodile" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(x), Graveyard);
        }
        "Enchanted River's Grasp" => {
            let d = t.add(db, A, "Wind Drake", Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[d.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 2);
            t.g.refresh();
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(d));
            let x = t.last(q);
            t.tap(d, true);
            assert_eq!(t.va(d), 0);
            assert!(!t.kw(d, "Flying"));
        }
        "Endrek Sahr, Master Breeder" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Rumbling Baloth", Hand);
            t.free(q);
            let q = t.tokens("Thrull", 4);
            let q = t.add(db, A, "Rumbling Baloth", Hand);
            t.free(q);
            t.check(t.last(x), Graveyard);
            let q = t.tokens("Thrull", 8);
        }
        "Enduring Renewal" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            t.check(t.last(y), Hand);
        }
        "Enlightened Confidant" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Forest", Library);
            t.all = true;
            t.hit(x);
            t.end();
            assert!(t.events.iter().any(|e| matches!(e, Event::Scried { .. })));
            t.check(t.last(y), Hand);
        }
        "Entity Tracker" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Glorious Anthem", Hand);
            t.cast(y);
            assert_eq!(t.hand(A), 1);
        }
        "Entropic Battlecruiser" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Colossal Dreadmaw", Battlefield);
            let u = t.add(db, A, "Colossal Dreadmaw", Battlefield);
            let z = t.add(db, B, "Runeclaw Bear", Hand);
            t.act(x);
            t.next();
            t.act(x);
            t.group(&[x]);
            t.check(t.last(z), Graveyard);
            assert_eq!(t.hp(B), 37);
        }
        "Epochrasite" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            t.check(t.last(x), Exile);
            assert!(t.va(t.last(x)) == 3);
        }
        "Erdwal Illuminator" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Thraben Inspector", Hand);
            t.cast(y);
            let q = t.tokens("Clue", 2);
        }
        "Erestor of the Council" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Plea for Power", Hand);
            t.cast(y);
            assert!(t.events.iter().any(|e| matches!(e, Event::Drew { .. })));
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.all_tokens(B).len(),1);assert!(t.kind(t.all_tokens(B)[0],"Treasure"));
        }
        "Eriette, the Beguiler" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Runeclaw Bear", Battlefield);
            let y = t.add(db, A, "Pacifism", Hand);
            t.spell(y, O(z));
            assert!(t.g.obj(z).controller == A);
        }
        "Erratic Apparition" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Glorious Anthem", Hand);
            let p = t.pow(x);
            t.cast(y);
            assert!(t.pow(x) == p + 2);
        }
        "Eshki Dragonclaw" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.va(x), 2);
            assert_eq!(t.hand(A), 1);
        }
        "Etali's Favor" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, A, "Memnite", Library);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            t.pt(y, 3, 3);
            t.has(y, "Trample");
            t.check(t.last(z), Battlefield);
        }
        "Ethereal Valkyrie" => {
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
            t.next();
            assert!(t.can(t.last(y)));
            t.next();let d=t.hand(A);t.group(&[x]);assert_eq!(t.hand(A),d);assert_eq!(t.amount(A,Exile),2);
        }
        "Eumidian Wastewaker" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Forest", Hand);
            let z = t.add(db, B, "Forest", Hand);
            t.group(&[x]);
            t.check(t.last(y), Graveyard);
            t.check(t.last(z), Graveyard);
            assert_eq!(t.hand(A), 2);
        }
        "Evercoat Ursine" => {
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let z = t.add(db, A, "Runeclaw Bear", Library);
            let u = t.add(db, A, "Runeclaw Bear", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.amount(A, Exile) == 2);
            t.next();
            t.hit(x);
            assert!(t.amount(A, Exile) == 1);
        }
        "Extraction Specialist" => {
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Battlefield);
        }
        "Extraplanar Lens" => {
            let f = t.add(db, A, "Forest", Battlefield);
            let y = t.add(db, A, "Forest", Battlefield);
            t.aim = O(f);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(f), Exile);
            t.mana(y);
            assert_eq!(t.g.player(A).pool.total(), 2);
        }
        "Ezuri, Claw of Progress" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.cast(q);
            let b = t.last(q);
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.va(b), 1);
        }
        "Fae Offering" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.end();
            let q = t.tokens("Food", 1);
            let q = t.tokens("Clue", 1);
            let q = t.tokens("Treasure", 1);
        }
        "Fandaniel, Telophoroi Ascian" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert!(t.events.iter().any(|e| matches!(e, Event::Scried { .. })));
            t.end();
            assert_eq!(t.hp(B), 36);
        }
        "Fang, Roku's Companion" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Isamaru, Hound of Konda", Battlefield);
            t.group(&[x]);
            assert!(t.pow(y) == 2 + t.pow(x));
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            t.check(t.last(x), Battlefield);
            let x = t.last(x);
            assert!(t.kind(x, "Spirit"));
        }
        "Fangorn, Tree Shepherd" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            t.tap(x, false);
            assert_eq!(t.g.player(A).pool.total(), 2);
            t.end();
            assert_eq!(t.g.player(A).pool.total(), 2);
        }
        "Faramir, Field Commander" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, A, "Birthday Escape", Hand);
            t.prefer = "Runeclaw Bear";
            t.cast(z);
            let q = t.tokens("Soldier", 1);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            t.end();
            assert_eq!(t.hand(A), 2);
        }
        "Farideh, Devil's Chosen" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Contact Other Plane", Hand);
            t.cast(y);
            t.has(x, "Flying");
            t.has(x, "Menace");
        }
        "Fastbond" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Hand);
            t.land(f);
            let f = t.add(db, A, "Forest", Hand);
            t.land(f);
            assert_eq!(t.hp(A), 39);
        }
        "Fathom Mage" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Rumbling Baloth", Hand);
            t.free(q);
            assert_eq!(t.va(x), 1);
            assert_eq!(t.hand(A), 1);
        }
        "Favored Enemy" => {
            let y = t.add(db, A, "Rumbling Baloth", Battlefield);
            let z = t.add(db, B, "Runeclaw Bear", Battlefield);
            let u = t.add(db, B, "Runeclaw Bear", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.events.iter().any(|e| matches!(e, Event::Fought { .. })));
            t.check(t.last(z), Graveyard);
            assert_eq!(t.va(y), 1);
        }
        "Fearsome Whelp" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Shivan Dragon", Hand);
            t.end();
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
        }
        "Feather, Radiant Arbiter" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, "Giant Growth", Hand);
            t.spell(q, O(x));
            assert_eq!(t.pow(y), 5);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::SpellCopied { .. })));
        }
        "Felhide Spiritbinder" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            t.group(&[x]);
            t.up();
            let q = t.tokens("Bear", 1);
            t.has(q[0], "Haste");
            t.end();
            assert_eq!(t.all_tokens(A).len(), 0);
        }
        "Felidar Sovereign" => {
            let x = t.add(db, A, n, Battlefield);
            t.phase(B, Step::Main1);
            t.until(|g| matches!(g.pending(), Decision::GameOver { .. }));
            assert!(t.events.iter().any(|e| matches!(e, Event::GameOver { .. })));
        }
        "Feral Ghoul" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            assert_eq!(t.va(x), 1);
            let p = t.pow(x);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert!(t.g.player(B).counters.values().sum::<i32>() == p);
        }
        "Fevered Visions" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            let z = t.add(db, B, "Runeclaw Bear", Hand);
            t.end();
            assert_eq!(t.hand(A), 1);
            t.phase(B, Step::End);
            assert_eq!(t.hp(B), 38);
            assert_eq!(t.hand(B), 4);
        }
        "Field-Tested Frying Pan" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Food", 1);
            let q = t.tokens("Halfling", 1);
            let y = q[0];
            assert!(t.g.obj(x).attached_to == Some(y));
            let z = t.add(db, A, "Revitalize", Hand);
            t.cast(z);
            assert_eq!(t.pow(y), 4);
            t.phase(B,Step::Main1);assert_eq!(t.pow(y),1);
        }
        "Fire Juggler" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, A, "Rumbling Baloth", Library);
            t.group(&[x]);
            t.block(z, x);
            t.check(t.last(z), Graveyard);
        }
        "Firesong and Sunspeaker" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.hp(A), 42);
            let y = t.add(db, A, "Revitalize", Hand);
            t.cast(y);
            assert_eq!(t.hp(A), 45);
            assert_eq!(t.hp(B), 35);
        }
        "Firion, Wild Rose Warrior" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Bonesplitter", Hand);
            t.free(q);
            let q = t.tokens("Equipment", 1);
            t.phase(B, Step::Upkeep);
            assert_eq!(t.all_tokens(A).len(), 0);
        }
        "Firkraag, Cunning Instigator" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            t.until(|g| g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            assert!(t
                .g
                .clone()
                .submit(B, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
            t.until(|g|g.active==A && g.step==Step::Main1 && ready(g));let v=t.add(db,A,"Juggernaut",Battlefield);t.next();let p=t.hand(A);let c=t.va(x);t.hit(v);assert_eq!(t.va(x),c+1);assert_eq!(t.hand(A),p+1);
        }
        "Flailing Drake" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Wind Drake", Battlefield);
            t.group(&[x]);
            t.block(z, x);
            t.pt(z, 3, 3);
        }
        "Floodgate" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let a = t.add(db, A, "Jump", Hand);
            t.spell(a, O(x));
            t.check(t.last(y), Graveyard);
            t.check(t.last(x), Graveyard);
        }
        "Force Bubble" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(A));
            assert_eq!(t.hp(A), 40);
            assert_eq!(t.va(x), 2);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(A));
            assert_eq!(t.hp(A), 40);
            t.check(t.last(x), Graveyard);
        }
        "Forethought Amulet" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Lightning Bolt", Hand);
            t.spell(y, P(A));
            assert_eq!(t.hp(A), 38);
            let z = t.add(db, A, "Gut Shot", Hand);
            t.spell(z, P(A));
            assert_eq!(t.hp(A), 37);
            t.yes = false;
            t.up();
            t.check(t.last(x), Graveyard);
        }
        "Forge Anew" => {
            let y = t.add(db, A, "Bonesplitter", Graveyard);
            let z = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Battlefield);
            let u = t.last(y);
            let p = t.spell_mana();
            t.phase(A, Step::BeginCombat);
            t.equip(u, z);
            assert!(t.spell_mana() == p);
        }
        "Forgeborn Phoenix" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let a = t.add(db, A, "Bonesplitter", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert!(!t.g.perpetual_effects_on(t.last(x)).is_empty());
            t.equip(a, y);
            t.hit(y);
            t.check(t.last(x), Battlefield);
            t.tap(t.last(x), true);
        }
        "Forgotten Ancient" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            assert_eq!(t.va(x), 1);
            t.count = Some(1);
            t.prefer = "Runeclaw Bear";
            t.up();
            assert_eq!(t.va(y), 1);
            assert_eq!(t.va(x), 0);
        }
        "Fortress Cyclops" => {
            let x = t.add(db, A, n, Battlefield);
            let p = t.pow(x);
            t.group(&[x]);
            assert!(t.pow(x) == p + 3);
        }
        "Foundry Beetle" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Bonesplitter", Hand);
            t.up();
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
        }
        "Fountainport Charmer" => {
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
        }
        "Franklin Richards, Ascendant" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.phase(A, Step::BeginCombat);
            t.check(t.last(y), Battlefield);
        }
        "Frantic Scapegoat" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.has(x, "Menace");
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.cast(q);
            let b = t.last(q);
            t.has(b, "Menace");
            assert!(!t.kw(x, "Menace"));
        }
        "Freestrider Lookout" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Forest", Library);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.check(t.last(y), Battlefield);
            t.tap(t.last(y), true);
        }
        "Frenzied Geistblaster" => {
            for _ in 0..20 {
                t.add(db, A, SH, Library);
            }
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Graveyard);
            t.held(A, "Shock");
        }
        "Frenzied Raider" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Duskwielder", Battlefield);
            t.group(&[y]);
            t.act(y);
            assert_eq!(t.va(x), 1);
        }
        "Gabriel Angelfire" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            t.has(x, "Flying");
        }
        "Galadriel of Lothlórien" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, A, "Birthday Escape", Hand);
            t.prefer = "Runeclaw Bear";
            t.cast(z);
            assert!(t.events.iter().any(|e| matches!(e, Event::Scried { .. })));
            assert!(t.g.battlefield.len() == 32);
        }
        "Galea, Kindler of Hope" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Bonesplitter", Library);
            t.free(y);
            t.check(t.last(y), Battlefield);
            assert!(t.g.obj(t.last(y)).attached_to == Some(x));
        }
        "Gallifrey Stands" => {
            let y = t.add(db, A, "The Ninth Doctor", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Hand);
            t.prefer = "The Ninth Doctor";
            t.up();
            t.check(t.last(y), Battlefield);
        }
        "Galloping Lizrog" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[y.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 2);
            t.g.refresh();
            t.count = Some(2);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(y), 0);
            assert_eq!(t.va(x), 4);
        }
        "Gandalf, Westward Voyager" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Library);
            let z = t.add(db, A, "Colossal Dreadmaw", Hand);
            t.cast(z);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::SpellCopied { .. })));
            assert_eq!(t.hand(B), 1);
        }
        "Garnet, Princess of Alexandria" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Journey test Saga", Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[y.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::Named("LORE".into()), 1);
            t.group(&[x]);
            assert_eq!(t.va(x), 1);
        }
        "Gathering Stone" => {
            let y = t.add(db, A, "Runeclaw Bear", Library);
            t.prefer = "Bear";
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Hand);
        }
        "Gavi, Nest Warden" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Divination", Hand);
            t.free(q);
            let q = t.tokens("Cat", 1);
        }
        "Geistchanneler" => {
            let y = t.add(db, A, "Divination", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
        }
        "Gemcutter Buccaneer" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Treasure", 1);
            t.tap(q[0], true);
            let z = q[0];
            t.equip(z, x);
            t.pt(x, 3, 3);
        }
        "Generous Plunderer" => {
            let x = t.add(db, A, n, Battlefield);
            t.next();
            let q = t.tokens("Treasure", 1);
            assert!(t.all_tokens(B).len() == 1);
            t.group(&[x]);
            assert_eq!(t.hp(B), 39);
        }
        "Genestealer Locus" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[y]);
            t.pt(y, 2, 3);
            t.enemy(z);
            assert_eq!(t.pow(z), 3);
        }
        "Genestealer Patriarch" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            assert_eq!(t.va(z), 1);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(z));
            let q = t.tokens("Tyranid", 1);
            t.pt(q[0], 4, 4);
        }
        "Geological Appraiser" => {
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Battlefield);
        }
        "Georgiou, Terran Emperor" => {
            let x = t.add(db, A, n, Battlefield);
            t.end();
            assert_eq!(t.hp(A), 0);
            assert_eq!(t.hand(A), 1);
            let q = t.tokens("Officer", 10);
        }
        "Ghastly Death Tyrant" => {
            t.count = Some(1);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.has(x, "Deathtouch");
        }
        "Ghitu Embercoiler" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let z = t.add(db, A, "Forest", Library);
            t.next();
            t.check(t.last(y), Exile);
            assert!(t.can(t.last(y)));
        }
        "Ghost Ark" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, A, "Memnite", Graveyard);
            t.act(x);
            t.act(z);
            t.check(t.last(z), Battlefield);
        }
        "Giant Inheritance" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            t.group(&[y]);
            let q = t.tokens("Role", 1);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            t.check(t.last(x), Hand);
        }
        "Giant Shark" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, O(z));
            t.group(&[x]);
            t.block(z, x);
            t.has(x, "Trample");
        }
        "Gift of Compleation" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Incubator", 1);
            t.ctr(q[0], 3);
        }
        "Gilgamesh, Master-at-Arms" => {
            let y = t.add(db, A, "Bonesplitter", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Battlefield);
            assert!(t.g.obj(t.last(y)).attached_to.is_some());
            t.next();let a=t.add(db,A,AX,Library);t.group(&[x]);t.check(t.last(a),Battlefield);
        }
        "Gisa, the Hellraiser" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            let q = t.tokens("Zombie", 2);
            t.tap(q[0], true);
        }
        "Goliath Hatchery" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Beast", 2);
            t.pt(q[0], 3, 3);
        }
        "Gor Muldrak, Amphinologist" => {
            let x = t.add(db, A, n, Battlefield);
            t.end();
            assert!(t.all_tokens(B).len() == 1);
            assert_eq!(t.all_tokens(A).len(), 0);
        }
        "Gorilla Pack" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(x), Graveyard);
        }
        "Grafted Exoskeleton" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let d = t.add(db, A, "Wind Drake", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.equip(x, y);
            t.has(y, "Infect");
            t.equip(x, d);
            t.check(t.last(y), Graveyard);
        }
        "Grafted Wargear" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let d = t.add(db, A, "Wind Drake", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.equip(x, y);
            t.pt(y, 5, 4);
            t.equip(x, d);
            t.check(t.last(y), Graveyard);
        }
        "Gravelgill Scoundrel" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            t.tap(y, true);
            assert!(!t.blocks(x, z));
        }
        "Greenbelt Rampager" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(x), Hand);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 1);
        }
        "Gremlin Tamer" => {
            let x = t.add(db, A, n, Battlefield);
            let v = t.add(db, A, "Glorious Anthem", Hand);
            t.cast(v);
            let q = t.tokens("Gremlin", 1);
        }
        "Greven, Predator Captain" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.group(&[x]);
            t.check(t.last(y), Graveyard);
            assert_eq!(t.hand(A), 2);
            assert_eq!(t.hp(A), 38);
        }
        "Grime Gorger" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Graveyard);
            let z = t.add(db, B, "Shock", Graveyard);
            t.group(&[x]);
            t.check(t.last(y), Exile);
            t.check(t.last(z), Exile);
            assert_eq!(t.va(x), 2);
        }
        "Grunn, the Lonely King" => {
            let q = t.add(db, A, n, Hand);
            t.kick(q);
            let x = t.last(q);
            assert_eq!(t.va(x), 5);
            t.next();
            t.group(&[x]);
            t.pt(x, 20, 20);
        }
        "Guardian Scalelord" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, A, "Runeclaw Bear", Graveyard);
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(y), 1);
            t.group(&[y]);
            t.check(t.last(z), Battlefield);
        }
        "Guardian of the Forgotten" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[y.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 1);
            t.g.refresh();
            let z = t.add(db, A, "Runeclaw Bear", Library);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            t.check(t.last(z), Battlefield);
            assert!(t.g.is_face_down(t.last(z)));
        }
        "Guide of Souls" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            assert_eq!(t.hp(A), 43);
            t.group(&[x]);
            assert!(t.kind(x, "Angel"));
            t.has(x, "Flying");
            assert_eq!(t.va(x), 3);
        }
        "Guidelight Pathmaker" => {
            let y = t.add(db, A, "Bonesplitter", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Battlefield);
            assert!(t.events.iter().any(|e| matches!(e, Event::Shuffled { .. })));
        }
        "Gul Dukat, Colonial Prefect" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.end();
            assert_eq!(t.hp(B), 36);
            assert_eq!(t.hp(A), 42);
        }
        "Gutter Grime" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            assert_eq!(t.va(x), 1);
            let q = t.tokens("Ooze", 1);
            t.pt(q[0], 1, 1);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            assert_eq!(t.va(x), 2);
            let q = t.tokens("Ooze", 2);
            for v in q {
                t.pt(v, 2, 2)
            }
        }
        "Guul Draz Overseer" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let f = t.add(db, A, "Swamp", Hand);
            t.land(f);
            assert_eq!(t.pow(y), 4);
        }
        "Gyox, Brutal Carnivora" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            t.end();
            assert_eq!(t.va(y), 1);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            assert!(t.events.iter().any(|e| matches!(e, Event::Shuffled { .. })));
            assert_eq!(t.lib(A), 31);
        }
        "Hakbal of the Surging Soul" => {
            let x = t.add(db, A, n, Battlefield);
            t.phase(A, Step::BeginCombat);
            assert!(t.events.iter().any(|e| matches!(e, Event::Explored { .. })));
            assert_eq!(t.hand(A), 1);
            t.group(&[x]);
            assert_eq!(t.hand(A), 0);
        }
        "Hamza, Might of the Yathan" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let f = t.add(db, A, "Forest", Hand);
            t.land(f);
            t.check(t.last(y), Battlefield);
            assert!(t.g.is_face_down(t.last(y)));
        }
        "Hardened Berserker" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            let p = t.spell_mana();
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.free(q);
            assert!(t.spell_mana() == p + 1);
        }
        "Haru, Hidden Talent" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Battlefield);
            t.aim = O(f);
            let y = t.add(db, A, "Hada Freeblade", Hand);
            t.cast(y);
            t.pt(f, 1, 1);
        }
        "Hashaton, Scarab's Fist" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Street Wraith", Hand);
            t.act(y);
            let q = t.tokens("Zombie", 1);
            t.pt(q[0], 4, 4);
            t.tap(q[0], true);
        }
        "Head of the Class" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Giant Growth", Hand);
            t.spell(q, O(x));
            assert!(!t.g.perpetual_effects_on(t.last(x)).is_empty());
        }
        "Heart of Bogardan" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            assert_eq!(t.va(x), 1);
            t.yes = false;
            t.up();
            t.check(t.last(x), Graveyard);
            assert_eq!(t.hp(B), 38);
        }
        "Heartbeat of Spring" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Battlefield);
            t.mana(f);
            assert_eq!(t.g.player(A).pool.total(), 2);
        }
        "Hellkite Tyrant" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Memnite", Battlefield);
            t.hit(x);
            assert!(t.g.obj(z).controller == A);
        }
        "Hidden Predators" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.pt(x, 4, 4);
            assert!(t.kind(x, "Beast"));
        }
        "Hidden Stag" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Forest", Hand);
            t.phase(B, Step::Main1);
            t.land(y);
            t.pt(x, 3, 2);
            t.phase(A, Step::Main1);
            let f = t.add(db, A, "Forest", Hand);
            t.land(f);
            assert!(!t.g.is_creature(x));
        }
        "Hofri Ghostforge" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            t.check(t.last(y), Exile);
            let q = t.tokens("Spirit", 1);
            let z = q[0];
            t.pt(z, 3, 3);
            t.has(z, "Haste");
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(z));
            t.check(t.last(y), Graveyard);
        }
        "Hokori, Dust Drinker" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Battlefield);
            t.mana(f);
            t.up();
            t.tap(f, false);
        }
        "Hollow Marauder" => {
            let z = t.add(db, B, "Runeclaw Bear", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Graveyard);
            assert_eq!(t.hand(A), 1);
        }
        "Hollowborn Barghest" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            assert_eq!(t.hp(B), 36);
        }
        "Horn of Plenty" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            assert_eq!(t.hand(A), 0);
            t.end();
            assert_eq!(t.hand(A), 1);
        }
        "Hot Pursuit" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.has(z, "Menace");
        }
        "Hullbreaker Horror" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            t.count = Some(0);
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            t.check(t.last(z), Hand);
        }
        "Hurkyl's Prodigy" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Powerstone", 1);
            t.tap(q[0], true);
            t.next();
            t.group(&[x]);
            assert!(!t.g.perpetual_effects_on(t.last(x)).is_empty());
        }
        "Ice Cave" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.free(q);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::Countered { .. })));
            t.dead(A, "Runeclaw Bear");
        }
        "Ichor Aberration" => {
            let m = t.add(db, A, "Memnite", Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[m.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 1);
            t.g.refresh();
            let x = t.add(db, A, n, Graveyard);
            let y = t.add(db, A, "Contentious Plan", Hand);
            t.cast(y);
            assert!(!t.g.perpetual_effects_on(t.last(x)).is_empty());
            assert!(t.can(t.last(x)));
        }
        "Ichor Rats" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 1);
            assert_eq!(t.g.player(B).counters.values().sum::<i32>(), 1);
        }
        "Idris, Soul of the TARDIS" => {
            let a = t.add(db, A, "Bonesplitter", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(a), Exile);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            t.check(t.last(a), Battlefield);
        }
        "Illusionist's Bracers" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Prodigal Sorcerer", Battlefield);
            t.equip(x, y);
            let ac=t.legal(y).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets.iter().flatten().any(|&v|v==P(B)))).unwrap();
            t.run(ac);
            assert_eq!(t.hp(B), 38);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::AbilityCopied { .. })));
        }
        "Impetuous Lootmonger" => {
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            let z = t.add(db, B, "Rumbling Baloth", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Graveyard);
            t.check(t.last(z), Exile);
            assert!(t.can(t.last(z)));
            let z = t.last(z);
            t.free(z);
            let q = t.tokens("Treasure", 1);
        }
        "Incinerator of the Guilty" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Rumbling Baloth", Graveyard);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.count = Some(4);
            t.hit(x);
            t.check(t.last(y), Exile);
            t.check(t.last(z), Graveyard);
        }
        "Indoraptor, the Perfect Hybrid" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, O(x));
            assert!(t.hp(B) == 40 - t.pow(x));
        }
        "Indris, the Hydrostatic Surge" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.lib(A), 34);
            assert!(t.events.iter().any(|e| matches!(e, Event::Shuffled { .. })));
            assert!(
                t.g.player(A)
                    .library
                    .iter()
                    .filter(|&&i| t.name(i) == "Lightning Bolt")
                    .count()
                    == 4
            );
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.hand(A), 1);
        }
        "Infected Defector" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            let q = t.tokens("Incubator", 1);
            t.ctr(q[0], 3);
        }
        "Infernal Sovereign" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            let f = t.add(db, A, "Forest", Hand);
            t.land(f);
            assert_eq!(t.hand(A), 2);
            assert_eq!(t.hp(A), 38);
        }
        "Infernal Vessel" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            t.check(t.last(x), Battlefield);
            let x = t.last(x);
            assert_eq!(t.va(x), 2);
            assert!(t.kind(x, "Demon"));
        }
        "Injector Crocodile" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            let q = t.tokens("Incubator", 1);
            t.ctr(q[0], 3);
        }
        "Ink Dissolver" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Merfolk of the Pearl Trident", Library);
            t.up();
            assert_eq!(t.lib(B), 26);
        }
        "Innocuous Researcher" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            t.group(&[x]);
            let q = t.tokens("Clue", 1);
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.hand(B), 1);
        }
        "Inquisitor Eisenhorn" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            let q = t.tokens("Clue", 2);
        }
        "Interface Ace" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            t.tap(x, false);
        }
        "Intet, the Dreamer" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            t.hit(x);
            t.check(t.last(y), Exile);
            assert!(t.can(t.last(y)));
        }
        "Intimidation Campaign" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hp(A), 41);
            assert_eq!(t.hp(B), 39);
            assert_eq!(t.hand(A), 1);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.check(t.last(x), Hand);
        }
        "Irma, Part-Time Mutant" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.phase(A, Step::BeginCombat);
            t.pt(x, 3, 3);
            assert_eq!(t.va(x), 1);
        }
        "Ironwill Forger" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let v =
                t.g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
            t.free(v);
            let v = t.last(v);
            t.aim = O(y);
            t.phase(A, Step::BeginCombat);
            t.has(y, "Myriad");
        }
        "Island Fish Jasconius" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            t.tap(x, true);
            t.up();
            t.tap(x, false);
        }
        "J. Jonah Jameson" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.has(y, "Menace");
            t.group(&[y]);
            let q = t.tokens("Treasure", 1);
        }
        "Jacob Frye" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Royal Assassin", Graveyard);
            t.hit(x);
            t.check(t.last(y), Exile);
            let v = t.find(A, "Royal Assassin");
        }
        "Janice Rand, Essential Aide" => {
            let x = t.add(db, A, n, Battlefield);
            let v =
                t.g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
            t.free(v);
            let v = t.last(v);
            assert_eq!(t.va(v), 1);
            assert_eq!(t.lib(A), 29);
            t.next();let l=t.lib(A);t.group(&[v]);assert_eq!(t.va(v),2);assert_eq!(t.lib(A),l-1);
        }
        "Jett Reno, Problem Solver" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            assert!(t.events.iter().any(|e| matches!(e, Event::Scried { .. })));
            t.next();let q=t.add(db,A,"Healing Salve",Hand);t.free(q);t.ctr(x,1);
        }
        "Jewel Mine Overseer" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.lib(A), 37);
            assert!(t.events.iter().any(|e| matches!(e, Event::Shuffled { .. })));
            t.up();
            assert!(t.amount(A, Exile) == 1);
        }
        "Jihad" => {
            let z = t.add(db, B, "Raging Goblin", Battlefield);
            let v = t.add(db, A, "Elite Vanguard", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.pow(v), 4);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(z));
            t.check(t.last(x), Graveyard);
        }
        "Johtull Wurm" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Battlefield);
            let p = t.pow(x);
            t.group(&[x]);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            t.run(Action::DeclareBlockers {
                blocks: vec![(z, x), (y, x)],
            });
            assert!(t.pow(x) == p - 2);
        }
        "Junji, the Midnight Sky" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            t.count = Some(1);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            t.check(t.last(y), Battlefield);
            assert_eq!(t.hp(A), 38);
        }
        "Junkblade Bruiser" => {
            let x = t.add(db, A, n, Battlefield);
            let p = t.pow(x);
            let q = t.add(db, A, "Rumbling Baloth", Hand);
            t.free(q);
            assert!(t.pow(x) == p + 2);
        }
        "K'un-Lun Warrior" => {
            let m = t.add(db, A, "Memnite", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(m), Graveyard);
            assert_eq!(t.hand(A), 1);
        }
        "Kadena's Silencer" => {
            let x = t.add(db, A, n, Hand);
            let x = t.mask(x);
            let y = t.add(db, B, "Prodigal Sorcerer", Battlefield);
            t.phase(B, Step::Main1);
            let a=t.legal(y).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets.iter().flatten().any(|&v|v==P(A)))).unwrap();
            t.submit(a);
            t.submit(Action::Pass);
            t.act(x);
            assert_eq!(t.hp(A), 40);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::AbilityCountered { .. })));
        }
        "Kamiz, Obscura Oculus" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            t.aim = O(y);
            t.group(&[y, m]);
            assert!(t.events.iter().any(|e| matches!(e, Event::Connived { .. })));
            t.has(m, "DoubleStrike");
        }
        "Kang Prime" => {
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
            assert!(t.va(t.last(y)) == 2);
            t.next();let y=t.add(db,A,BEAR,Library);t.group(&[x]);t.check(t.last(y),Exile);assert_eq!(t.va(t.last(y)),2);
        }
        "Kangee, Aerie Keeper" => {
            let x = t.add(db, A, n, Hand);
            let mut a = Action::cast(x, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.x = 2;
                choices.kicked = true
            };
            t.run(a);
            assert!(t.va(t.last(x)) == 2);
        }
        "Karazikar, the Eye Tyrant" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            t.tap(z, true);
        }
        "Kastral, the Windcrested" => {
            let x = t.add(db, A, n, Battlefield);
            t.count = Some(1);
            t.hit(x);
            assert_eq!(t.va(x), 1);
        }
        "Kate Stewart" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Calciderm", Hand);
            t.cast(y);
            let q = t.tokens("Soldier", 1);
            let p = t.pow(x);
            t.group(&[x]);
            assert!(t.pow(x) == p + 4);
        }
        "Keeper of Progenitus" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Battlefield);
            t.mana(f);
            assert_eq!(t.g.player(A).pool.total(), 2);
        }
        "Keeper of the Quiet Hour" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Jace", 1);
            t.ctr(q[0], 2);
        }
        "Kellan Joins Up" => {
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
            let z = t.add(db, A, "Isamaru, Hound of Konda", Hand);
            t.cast(z);
            let z = t.last(z);
            assert_eq!(t.va(z), 1);
        }
        "Keranos, God of Storms" => {
            let x = t.add(db, A, n, Battlefield);
            t.next();
            assert_eq!(t.hand(A), 2);
        }
        "Kethek, Crucible Goliath" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Rumbling Baloth", Battlefield);
            let z = t.add(db, A, "Runeclaw Bear", Library);
            t.end();
            t.check(t.last(y), Graveyard);
            t.check(t.last(z), Battlefield);
        }
        "Khârn the Betrayer" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, O(x));
            assert!(t.g.obj(x).controller == B);
            assert_eq!(t.hand(A), 2);
        }
        "Kid Loki" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Divination", Hand);
            t.free(q);
            assert_eq!(t.va(x), 1);
            t.has(x, "Hexproof");
        }
        "Kimahri, Valiant Guardian" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.va(x), 1);
            t.tap(z, true);
            t.pt(x, 5, 5);
        }
        "King of the Oathbreakers" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Giant Growth", Hand);
            t.spell(q, O(x));
            assert!(t.g.is_phased_out(x));
            t.up();
            let q = t.tokens("Spirit", 1);
            t.tap(q[0], true);
        }
        "Kitesail Larcenist" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.all = true;
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.kind(y, "Treasure"));
            assert!(t.kind(z, "Treasure"));
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            t.pt(y, 2, 2);
            t.pt(z, 4, 4);
        }
        "Kitt Kanto, Mayhem Diva" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Citizen", 1);
            t.aim = O(y);
            t.phase(A, Step::BeginCombat);
            t.has(y, "Trample");
            assert_eq!(t.pow(y), 4);
        }
        "Kjeldoran Home Guard" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.va(x), 1);
            let q = t.tokens("Deserter", 1);
        }
        "Knights of the Black Rose" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::BecameMonarch { .. })));
            t.enemy(z);
            t.phase(B, Step::End);
            assert_eq!(t.hp(B), 38);
        }
        "Knowledge Pool" => {
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
            assert_eq!(t.lib(B), 27);
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            t.check(t.last(y), Battlefield);
        }
        "Kotis, Sibsig Champion" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            let z = t.add(db, A, "Forest", Graveyard);
            let u = t.add(db, A, "Swamp", Graveyard);
            let v = t.add(db, A, "Memnite", Graveyard);
            t.free(y);
            t.check(t.last(y), Battlefield);
            assert_eq!(t.va(x), 2);
        }
        "Kratos, Stoic Father" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 1);
            t.end();
            assert_eq!(t.va(x), 1);
        }
        "Kros, Defense Contractor" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.up();
            assert_eq!(t.va(z), 1);
            t.tap(z, true);
            t.has(z, "Trample");
        }
        "Kuroki, Thief of Talents" => {
            let x = t.add(db, A, n, Battlefield);
            t.count = Some(1);
            t.end();
            assert_eq!(t.va(x), 2);
        }
        "Kíli the Resourceful" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Bonesplitter", Hand);
            t.free(q);
            let q = t.add(db, A, "Bonesplitter", Hand);
            t.free(q);
            assert_eq!(t.hand(A), 1);
        }
        "Lae'zel, Githyanki Warrior" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let y = t.add(db, B, "Shock", Hand);
            t.phase(B, Step::Main1);
            t.spell(y, O(x));
            t.check(t.last(x), Battlefield);
            assert!(t.last(x) != x);
        }
        "Lagrella, the Magpie" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.all = true;
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
            t.check(t.last(z), Exile);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            t.check(t.last(y), Battlefield);
            t.check(t.last(z), Battlefield);
            let y = t.last(y);
            assert_eq!(t.va(y), 2);
        }
        "Lashknife Barrier" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hand(A), 1);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, O(y));
            assert_eq!(t.g.obj(y).damage, 1);
        }
        "Last Laugh" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            assert_eq!(t.hp(A), 39);
            assert_eq!(t.hp(B), 39);
            t.check(t.last(x), Graveyard);
        }
        "Last Light of Durin's Day" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Mountain", Hand);
            t.land(f);
            assert_eq!(t.va(x), 1);
        }
        "Last Voyage of the _____" => {
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            t.g.set_sticker_sheets(A, mtgb_sa::sticker_sheets().unwrap());
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::StickerPlaced { .. })));
            t.check(t.last(y), Battlefield);
            assert!(t.g.obj(x).attached_to == Some(t.last(y)));
            let v = t.add(db, A, "Disenchant", Hand);
            t.spell(v, O(x));
            t.check(t.last(y), Graveyard);
        }
        "Lavaleaper" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Battlefield);
            t.mana(f);
            assert_eq!(t.g.player(A).pool.total(), 2);
            t.has(x, "Haste");
        }
        "Lazav, Familiar Stranger" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Rumbling Baloth", Graveyard);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.check(t.last(y), Exile);
            assert_eq!(t.va(x), 1);
            t.pt(x, 5, 5);
        }
        "Lazav, Wearer of Faces" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Rumbling Baloth", Graveyard);
            t.group(&[x]);
            t.check(t.last(y), Exile);
            let q = t.tokens("Clue", 1);
            let u = q[0];
            t.act(u);
            t.pt(x, 4, 4);
        }
        "Leaf-Crowned Elder" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Treefolk Harbinger", Library);
            t.up();
            t.check(t.last(y), Battlefield);
        }
        "Legolas, Counter of Kills" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            let q = t.add(db, A, "Opt", Hand);
            t.free(q);
            t.tap(x, false);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(z));
            assert_eq!(t.va(x), 1);
        }
        "Leyline of Combustion" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Shock", Hand);
            t.phase(B, Step::Main1);
            t.spell(y, P(A));
            assert_eq!(t.hp(B), 38);
        }
        "Lich's Tomb" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(A));
            assert!(t.g.battlefield.len() == 28);
        }
        "Liege of the Hollows" => {
            let x = t.add(db, A, n, Battlefield);
            t.count = Some(2);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            let q = t.tokens("Squirrel", 2);
        }
        "Liege of the Tangle" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Battlefield);
            t.aim = O(f);
            t.hit(x);
            t.pt(f, 8, 8);
            assert_eq!(t.va(f), 1);
        }
        "Liesa, Shroud of Dusk" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            assert_eq!(t.hp(A), 38);
        }
        "Lightfoot Rogue" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::DiceRolled { .. })));
            t.has(x, "Deathtouch");
        }
        "Lightform" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let y = t.g.obj(x).attached_to.unwrap();
            assert!(t.g.is_face_down(y));
            t.has(y, "Flying");
            t.has(y, "Lifelink");
        }
        "Lightning Runner" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 2);
        }
        "Limited Resources" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.g.battlefield.len() == 11);
            let f = t.add(db, A, "Forest", Hand);
            assert!(!t.can(f));
        }
        "Living Lore" => {
            let y = t.add(db, A, "Divination", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
            t.pt(x, 3, 3);
            t.next();
            t.hit(x);
            t.check(t.last(x), Graveyard);
            t.check(t.last(y), Graveyard);
            assert_eq!(t.hand(A), 3);
        }
        "Loathsome Curator" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Runeclaw Bear", Battlefield);
            t.prefer = "Runeclaw Bear";
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Graveyard);
            t.check(t.last(z), Graveyard);
        }
        "Locus Cobra" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Hand);
            t.land(f);
            assert_eq!(t.g.player(A).pool.total(), 1);
            assert_eq!(t.va(x),0);t.next();let y=t.add(db,A,"Cloudpost",Hand);t.land(y);t.ctr(x,1);
        }
        "Lord Xander, the Collector" => {
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            let v = t.add(db, B, "Forest", Hand);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let u = t.add(db, B, "Memnite", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hand(B), 1);
            t.next();
            t.group(&[x]);
            assert_eq!(t.lib(B), 15);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert!(t.armed(B) == 1);
        }
        "Lucy MacLean, Positively Armed" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Raise the Alarm", Hand);
            t.cast(y);
            assert!(t.all_tokens(B).len() == 1);
            assert_eq!(t.hand(A), 1);
        }
        "Lurebound Scarecrow" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(x), Graveyard);
        }
        "Lynde, Cheerful Tormentor" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Curse of Chaos", Hand);
            t.spell(y, P(B));
            let y = t.last(y);
            let z = t.add(db, A, "Disenchant", Hand);
            t.spell(z, O(y));
            t.end();
            t.check(t.last(y), Battlefield);
            t.up();
            assert_eq!(t.hand(A), 2);
        }
        "M'Baku, Jabari Chieftain" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.end();
            t.next();
            t.group(&[y]);
            t.has(y, "Trample");
            assert_eq!(t.pow(y), 3);
        }
        "Mace of Disruption" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, A, "Runeclaw Bear", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.equip(x, y);
            t.group(&[y]);
            assert_eq!(t.pow(y), 3);
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
        }
        "Maddening Hex" => {
            let z = t.add(db, B, "Shock", Hand);
            let q = t.add(db, A, n, Hand);
            t.spell(q, P(B));
            let x = t.last(q);
            t.phase(B, Step::Main1);
            t.spell(z, P(A));
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::DiceRolled { .. })));
            assert!(t.hp(B) < 40);
        }
        "Maelstrom Muse" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            let p = t.spell_mana();
            let q = t.add(db, A, "Divination", Hand);
            t.free(q);
            assert_eq!(t.spell_mana(), p + 1);
        }
        "Magister of Worth" => {
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.g.obj(t.last(y)).zone == Battlefield || t.g.obj(t.last(z)).zone == Graveyard);
        }
        "Magmasaur" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(x), 5);
            t.yes = false;
            t.up();
            t.check(t.last(x), Graveyard);
            assert_eq!(t.hp(A), 35);
            assert_eq!(t.hp(B), 35);
        }
        "Magmatic Galleon" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Graveyard);
            let q = t.tokens("Treasure", 1);
        }
        "Malcolm, Alluring Scoundrel" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.va(x), 1);
            assert!(t.events.iter().any(|e| matches!(e, Event::Drew { .. })));
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::Discarded { .. })));
        }
        "Mammoth Harness" => {
            let d = t.add(db, A, "Wind Drake", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(d));
            let x = t.last(q);
            assert!(!t.kw(d, "Flying"));
            t.group(&[d]);
            t.block(z, d);
            t.has(z, "FirstStrike");
        }
        "Mana Flare" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Battlefield);
            t.mana(f);
            assert_eq!(t.g.player(A).pool.total(), 2);
        }
        "Mangled Soulrager" => {
            let v = t.add(db, A, "Elite Vanguard", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.pt(v, 1, 2);
            let q = t.add(db, A, "Elite Vanguard", Hand);
            t.cast(q);
            let v = t.last(q);
            t.pt(v, 1, 2);
        }
        "Manta Ray" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(x), Graveyard);
        }
        "Marauding Dreadship" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Incubator", 1);
            t.ctr(q[0], 2);
        }
        "Marauding Sphinx" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert!(t.events.iter().any(|e| matches!(e, Event::Scried { .. })));
        }
        "Marchesa, Dealer of Death" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.lib(A), 28);
        }
        "Market Gnome" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert_eq!(t.hp(A), 41);
            assert_eq!(t.hand(A), 1);
        }
        "Marooned" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(z));
            let x = t.last(q);
            t.tap(z, true);
            t.phase(B, Step::Main1);
            t.tap(z, true);
        }
        "Marshland Hordemaster" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(!t.g.perpetual_effects_on(t.last(x)).is_empty());
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert_eq!(t.hp(A), 41);
            assert_eq!(t.hp(B), 39);
        }
        "Massimo, the Magician" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Shock", Graveyard);
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.cast(q);
            let b = t.last(q);
            t.check(t.last(y), Exile);
            t.next();
            t.hit(b);
            assert_eq!(t.hp(B), 36);
        }
        "Master of Barbs" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.pow(y), 3);
        }
        "Master of the Veil" => {
            let x = t.add(db, A, n, Hand);
            let y = t.add(db, A, "Willbender", Battlefield);
            t.aim = O(y);
            t.flip(x);
            assert!(t.g.is_face_down(y));
        }
        "Matoya, Archon Elder" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Opt", Hand);
            t.free(q);
            assert_eq!(t.hand(A), 2);
        }
        "Maular, the Next Evolution" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Ancient Silver Dragon", Battlefield);
            let p = t.pow(y);
            t.group(&[y]);
            assert!(t.pow(y) == p * 2);
        }
        "Maulfist Revolutionary" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[y.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 1);
            t.g.refresh();
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(y), 2);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert_eq!(t.va(y), 3);
        }
        "Mayael's Aria" => {
            let x = t.add(db, A, n, Battlefield);
            let r = t.add(db, A, "Rumbling Baloth", Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[r.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 6);
            t.g.refresh();
            t.up();
            assert_eq!(t.va(r), 7);
            assert_eq!(t.hp(A), 50);
        }
        "Meathook Massacre II" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast_x(x, 1);
            t.check(t.last(y), Battlefield);
            assert_eq!(t.hp(A), 37);
        }
        "Medomai the Ageless" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            t.phase(A, Step::Upkeep);
            assert!(t.g.turn == 6);
        }
        "Mendicant Core, Guidelight" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.next();
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.next();
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.next();
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            assert_eq!(t.all_tokens(A).len(), 1);
        }
        "Merchant Ship" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.hp(A), 42);
        }
        "Mercurial Spelldancer" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.va(x), 2);
            t.hit(x);
            assert_eq!(t.va(x), 0);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.hp(B), 30);
        }
        "Meren of Clan Nel Toth" => {
            let x = t.add(db, A, n, Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(m));
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 1);
            t.end();
            t.check(t.last(m), Battlefield);
        }
        "Metamorphic Alteration" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.prefer = "Rumbling Baloth";
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            t.pt(y, 4, 4);
        }
        "Mighty Servant of Leuk-o" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let u = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.act(x);
            t.hit(x);
            assert_eq!(t.hand(A), 2);
        }
        "Miles \"Tails\" Prower" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Smuggler's Copter", Hand);
            t.cast(y);
            assert_eq!(t.hand(A), 1);
        }
        "Mind's Dilation" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Memnite", Hand);
            let z = t.add(db, B, "Runeclaw Bear", Library);
            let u = t.add(db, B, "Forest", Library);
            t.phase(B, Step::Main1);
            t.cast(y);
            t.check(t.last(y), Battlefield);
            assert!(t.g.obj(t.last(z)).controller == A);
        }
        "Mindseeker Oculus" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Jace", 1);
            t.ctr(q[0], 4);
        }
        "Minion Reflector" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.free(q);
            let q = t.tokens("Bear", 1);
            t.has(q[0], "Haste");
            t.end();
            assert_eq!(t.all_tokens(A).len(), 0);
        }
        "Minthara, Merciless Soul" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(m));
            t.end();
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 1);
            assert_eq!(t.pow(y), 3);
        }
        "Mirko, Obsessive Theorist" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Memnite", Graveyard);
            let v = t.add(db, A, "Consider", Hand);
            t.cast(v);
            assert_eq!(t.va(x), 1);
            t.end();
            t.check(t.last(y), Battlefield);
            assert!(t.va(t.last(y)) == 1);
        }
        "Mirror-Style Master" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.group(&[y]);
            let q = t.tokens("Bear", 1);
            t.phase(A, Step::Main2);
            assert_eq!(t.all_tokens(A).len(), 0);
        }
        "Mirrorworks" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            assert_eq!(t.all_tokens(A).len(), 1);
        }
        "Mischievous Lookout" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Bonesplitter", Graveyard);
            t.free(y);
            t.check(t.last(y), Battlefield);
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
            let y = t.last(y);
            assert!(t.kind(y, "Rat"));
            t.pt(y, 2, 1);
        }
        "Mist of Stagnation" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            t.mana(f);
            t.up();
            t.tap(f, false);
        }
        "Mistbind Clique" => {
            let y = t.add(db, A, "Faerie Seer", Battlefield);
            let z = t.add(db, B, "Forest", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
            t.tap(z, true);
        }
        "Mizzix of the Izmagnus" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 1);
            let p = t.spell_mana();
            let q = t.add(db, A, "Divination", Hand);
            t.free(q);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 2);
            assert!(t.spell_mana() == p + 2);
        }
        "Mizzix, Replica Rider" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Think Twice", Graveyard);
            t.free(y);
            assert_eq!(t.hand(A), 2);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::SpellCopied { .. })));
        }
        "Molten-Core Maestro" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.va(x), 1);
        }
        "Monoist Gravliner" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.act(x);
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
            t.has(y, "Deathtouch");
            t.has(y, "Lifelink");
        }
        "Monstrous Vortex" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let z = t.add(db, A, "Colossal Dreadmaw", Hand);
            t.cast(z);
            t.check(t.last(y), Battlefield);
        }
        "Moraug, Fury of Akoum" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            t.phase(A, Step::Main2);
            let f = t.add(db, A, "Forest", Hand);
            t.land(f);
            t.group(&[x]);
            assert!(t.g.turn == 5);
        }
        "Ms. Marvel, Kamala Khan" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Giant Growth", Hand);
            t.spell(q, O(y));
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.pow(x), 1);
        }
        "Mtenda Lion" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.hp(B), 40);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::DamagePrevented { .. })));
        }
        "Muddle, the Ever-Changing" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Rumbling Baloth", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.pt(x, 4, 4);
            t.has(x, "Myriad");
        }
        "Myrkul, Lord of Bones" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            t.check(t.last(y), Exile);
            assert_eq!(t.all_tokens(A).len(), 1);
            let z = t.all_tokens(A)[0];
            assert!(!t.g.is_creature(z));
        }
        "Nafs Asp" => {
            let x = t.add(db, A, n, Battlefield);
            t.yes = false;
            t.hit(x);
            t.phase(B, Step::Main1);
            assert_eq!(t.hp(B), 38);
        }
        "Nahiri, Forged in Fury" => {
            let x = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Bonesplitter", Battlefield);
            let y = t.add(db, A, "Bonesplitter", Library);
            t.equip(a, x);
            t.hit(x);
            t.check(t.last(y), Exile);
            assert!(t.can(t.last(y)));
            let p = t.spell_mana();
            let y = t.last(y);
            let a=t.legal(y).into_iter().find(|a|matches!(a,Action::Cast{choices,..}if choices.alt==Some(mtg_engine::decision::AltCast::PermitCost))).unwrap();
            t.run(a);
            assert!(t.spell_mana() == p);
        }
        "Najal, the Storm Runner" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            let p = t.hp(B);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert!(t.hp(B) == p - 4);
        }
        "Nalfeshnee" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let z = t.add(db, A, "Reckless Impulse", Hand);
            t.cast(z);
            t.check(t.last(y), Exile);
            let y = t.last(y);
            t.free(y);
            let q = t.tokens("Bear", 1);
            t.end();
            assert_eq!(t.all_tokens(A).len(), 0);
        }
        "Namazu Trader" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hp(A), 39);
            let q = t.tokens("Treasure", 1);
            t.next();
            t.group(&[x]);
            assert!(t.events.iter().any(|e| matches!(e, Event::Scried { .. })));
        }
        "Nath's Elite" => {
            let y = t.add(db, A, "Rumbling Baloth", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(x), 1);
        }
        "Nazahn, Revered Bladesmith" => {
            let y = t.add(db, A, "Bonesplitter", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Hand);
            assert!(t.events.iter().any(|e| matches!(e, Event::Shuffled { .. })));
            let e=t.add(db,A,AX,Battlefield);let z=t.add(db,B,BEAR,Battlefield);t.next();t.equip(e,x);t.aim=O(z);t.group(&[x]);t.tap(z,true);
        }
        "Nazar, the Velvet Fang" => {
            let x = t.add(db, A, n, Battlefield);
            for _ in 0..3 {
                let y = t.add(db, A, "Revitalize", Hand);
                t.cast(y)
            }
            assert_eq!(t.va(x), 3);
            t.group(&[x]);
            assert_eq!(t.va(x), 0);
            assert_eq!(t.hand(A), 6);
            assert_eq!(t.hp(A), 46);
        }
        "Nazgûl" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(x), 1);
        }
        "Neera, Wild Mage" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let z = t.add(db, A, "Memnite", Hand);
            t.cast(z);
            t.check(t.last(z), Library);
            t.check(t.last(y), Battlefield);
        }
        "Neerdiv, Devious Diver" => {
            let x = t.add(db, A, n, Battlefield);
            let p = t.pow(x);
            t.group(&[x]);
            assert!(t.lib(B) == 30 - usize::try_from(p).unwrap());
            t.next();let h=t.hand(A);let v=t.add(db,A,"Think Twice",Graveyard);t.free(v);t.ctr(x,1);assert_eq!(t.hand(A),h+2);
        }
        "Nerd Rage" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            for _ in 0..8 {
                t.add(db, A, F, Hand);
            }
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            assert_eq!(t.hand(A), 10);
            t.group(&[y]);
            t.pt(y, 12, 12);
        }
        "Nexus of Becoming" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            t.prefer = "Runeclaw Bear";
            t.phase(A, Step::BeginCombat);
            t.check(t.last(y), Exile);
            let q = t.tokens("Golem", 1);
            t.pt(q[0], 3, 3);
        }
        "Nicanzil, Current Conductor" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Merfolk Branchwalker", Hand);
            let z = t.add(db, A, "Runeclaw Bear", Library);
            t.cast(y);
            assert_eq!(t.va(x), 1);
            assert!(t.events.iter().any(|e| matches!(e, Event::Explored { .. })));
        }
        "Nightmare Shepherd" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            t.check(t.last(y), Exile);
            let q = t.tokens("Nightmare", 1);
            t.pt(q[0], 1, 1);
        }
        "Nihilith" => {
            let x = t.add(db, A, n, Hand);
            t.act(x);
            t.check(t.last(x), Exile);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(z));
            assert!(t.va(t.last(x)) == 6);
        }
        "Nikya of the Old Ways" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Battlefield);
            t.mana(f);
            assert_eq!(t.g.player(A).pool.total(), 2);
        }
        "Nimble Trapfinder" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Mother of Runes", Battlefield);
            let v = t.add(db, A, "Changeling Outcast", Battlefield);
            let z = t.add(db, A, "Prodigal Sorcerer", Battlefield);
            t.hit(x);
            assert_eq!(t.hand(A), 1);
        }
        "Nimrodel Watcher" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let p = t.pow(x);
            let q = t.add(db, A, "Opt", Hand);
            t.free(q);
            let q = t.add(db, A, "Opt", Hand);
            t.free(q);
            assert!(t.pow(x) == p + 1);
            t.group(&[x]);
            assert!(!t.blocks(x, z));
        }
        "Nine Lives" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(A));
            assert_eq!(t.hp(A), 40);
            assert_eq!(t.va(x), 1);
            let y = t.add(db, A, "Disenchant", Hand);
            t.submit(Action::cast(y, vec![O(x)]));
            t.until(|g| matches!(g.pending(), Decision::GameOver { .. }));
            assert!(t.g.player(A).lost);
        }
        "Nissa, Resurgent Animist" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Hand);
            t.land(f);
            assert_eq!(t.g.player(A).pool.total(), 1);
        }
        "Northern Air Temple" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hp(B), 39);
            assert_eq!(t.hp(A), 41);
        }
        "Null Profusion" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            assert_eq!(t.hand(A), 1);
            let f = t.add(db, A, "Forest", Hand);
            t.land(f);
            assert_eq!(t.hand(A), 2);
        }
        "Ob Nixilis, Captive Kingpin" => {
            let x = t.add(db, A, n, Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            t.hit(m);
            assert_eq!(t.va(x), 1);
            t.check(t.last(y), Exile);
            assert!(t.can(t.last(y)));
        }
        "Obstinate Baloth" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hp(A), 44);
        }
        "Old One Eye" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Tyranid", 1);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            let z = t.add(db, A, "Runeclaw Bear", Hand);
            t.next();
            t.check(t.last(x), Hand);
        }
        "Old Rutstein" => {
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Insect", 1);
            t.up();
            let q = t.tokens("Treasure", 1);
        }
        "Olivia, Mobilized for War" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Forest", Hand);
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.cast(q);
            let b = t.last(q);
            t.check(t.last(y), Graveyard);
            assert_eq!(t.va(b), 1);
            t.has(b, "Haste");
            assert!(t.kind(b, "Vampire"));
        }
        "Omarthis, Ghostfire Initiate" => {
            let y = t.add(db, A, n, Hand);
            t.cast_x(y, 2);
            let x = t.last(y);
            assert_eq!(t.va(x), 2);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert!(
                t.g.battlefield
                    .iter()
                    .filter(|&&i| t.g.is_face_down(i))
                    .count()
                    == 2
            );
        }
        "Omen Machine" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Forest", Library);
            t.phase(B, Step::Main1);
            t.check(t.last(y), Battlefield);
            assert_eq!(t.hand(B), 0);
        }
        "Omnath, Locus of the Roil" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hp(B), 39);
            let f = t.add(db, A, "Forest", Hand);
            t.land(f);
            assert_eq!(t.va(x), 1);
            assert_eq!(t.hand(A), 1);
        }
        "Opal Avenger" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.pt(x, 3, 5);
            assert!(t.kind(x, "Soldier"));
        }
        "Opal Titan" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            t.phase(B, Step::Main1);
            t.cast(y);
            t.pt(x, 4, 4);
            assert!(t.kind(x, "Giant"));
        }
        "Opportunistic Dragon" => {
            let z = t.add(db, B, "Memnite", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.g.obj(z).controller == A);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert!(t.g.obj(z).controller == B);
        }
        "Optimistic Scavenger" => {
            let x = t.add(db, A, n, Battlefield);
            let v = t.add(db, A, "Glorious Anthem", Hand);
            t.cast(v);
            assert_eq!(t.va(x), 1);
        }
        "Oros, the Avenger" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.hit(x);
            t.check(t.last(y), Graveyard);
        }
        "Osseous Sticktwister" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Forest", Graveyard);
            let z = t.add(db, A, "Shock", Graveyard);
            let u = t.add(db, A, "Memnite", Graveyard);
            t.end();
            assert!(t.hp(B) == 40 - t.pow(x));
        }
        "Overabundance" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Battlefield);
            t.mana(f);
            assert_eq!(t.g.player(A).pool.total(), 2);
            assert_eq!(t.hp(A), 39);
        }
        "Overcooked" => {
            let x = t.add(db, A, n, Battlefield);
            t.end();
            let q = t.tokens("Food", 1);
        }
        "Overzealous Muscle" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.has(x, "Indestructible");
        }
        "Pact Weapon" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, A, "Forest", Hand);
            let u = t.add(db, A, "Rumbling Baloth", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.equip(x, y);
            t.group(&[y]);
            t.check(t.last(u), Hand);
            assert_eq!(t.hp(A), 36);
            assert_eq!(t.pow(y), 6);
        }
        "Pantlaza, Sun-Favored" => {
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Battlefield);
        }
        "Parallel Thoughts" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.amount(A, Exile) == 7);
            assert!(t.events.iter().any(|e| matches!(e, Event::Shuffled { .. })));
            t.next();
            assert!(t.amount(A, Exile) == 6);
        }
        "Paroxysm" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            t.up();
            t.check(t.last(y), Graveyard);
        }
        "Path of Bravery" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            t.group(&[y, m]);
            assert_eq!(t.hp(A), 42);
        }
        "Peerless Samurai" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            let p = t.spell_mana();
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.free(q);
            assert!(t.spell_mana() == p + 1);
        }
        "Penregon Besieged" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let x = t.add(db, A, n, Battlefield);
            t.end();
            assert!(!t.g.perpetual_effects_on(t.last(z)).is_empty());
            t.pt(z, 3, 3);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(z));
            t.check(t.last(x), Graveyard);
        }
        "Permeating Mass" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            t.block(z, x);
            t.phase(A, Step::Main2);
            t.pt(z, 1, 3);
        }
        "Perplexing Chimera" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            t.phase(B, Step::Main1);
            let mut u = t.clone();
            let s = u.add(db, B, SH, Hand);
            u.spell(s, P(A));
            assert_eq!(u.hp(A), 40);
            assert_eq!(u.hp(B), 38);
            t.cast(y);
            assert!(t.g.obj(x).controller == B);
            assert!(t.g.obj(t.last(y)).controller == A);
        }
        "Persistent Marshstalker" => {
            let x = t.add(db, A, n, Graveyard);
            let y = t.add(db, A, "Ravenous Rats", Battlefield);
            for _ in 0..6 {
                t.add(db, A, F, Graveyard);
            }
            t.group(&[y]);
            t.check(t.last(x), Battlefield);
            t.tap(t.last(x), true);
        }
        "Phage the Untouchable" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            t.until(|g| matches!(g.pending(), Decision::GameOver { .. }));
            assert!(t.g.player(B).lost);
        }
        "Pharika's Spawn" => {
            let x = t.add(db, A, n, Graveyard);
            let y = t.add(db, A, "Forest", Graveyard);
            let u = t.add(db, A, "Forest", Graveyard);
            let v = t.add(db, A, "Forest", Graveyard);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.free(x);
            t.check(t.last(x), Battlefield);
            assert!(t.va(t.last(x)) == 2);
            t.check(t.last(z), Graveyard);
        }
        "Phyresis Roach" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert!(!t.g.perpetual_effects_on(t.last(x)).is_empty());
        }
        "Phyrexian Vatmother" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 1);
        }
        "Phyrexian Vindicator" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, O(x));
            assert_eq!(t.g.obj(x).damage, 0);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::DamagePrevented { .. })));
            assert_eq!(t.hp(B), 38);
        }
        "Pin Collection" => {
            t.g.set_sticker_sheets(A, mtgb_sa::sticker_sheets().unwrap());
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast_x(x, 6);
            let x = t.last(x);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::StickerPlaced { .. })));
            t.equip(x, y);
            assert_eq!(t.pow(y), 3);
        }
        "Pit Scorpion" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.g.player(B).counters.values().sum::<i32>(), 1);
        }
        "Planar Chaos" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::CoinFlipped { .. })));
        }
        "Plargg and Nassari" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let z = t.add(db, B, "Memnite", Library);
            let u = t.add(db, B, "Forest", Library);
            t.up();
            assert!(t.armed(A) == 2);
        }
        "Poetic Ingenuity" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Colossal Dreadmaw", Battlefield);
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            let q = t.tokens("Dinosaur", 1);
            t.group(&[y]);
            let q = t.tokens("Treasure", 1);
        }
        "Polterheist" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Memnite", Library);
            t.group(&[x]);
            t.check(t.last(z), Exile);
        }
        "Porphyry Nodes" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let x = t.add(db, A, n, Battlefield);
            t.up();
            t.check(t.last(y), Graveyard);
            t.check(t.last(x), Graveyard);
        }
        "Possessed Portal" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            let z = t.add(db, B, "Runeclaw Bear", Hand);
            t.end();
            t.check(t.last(y), Graveyard);
            t.check(t.last(z), Graveyard);
        }
        "Precipitous Drop" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(z));
            let x = t.last(q);
            t.pt(z, 2, 2);
            assert!(t.g.seat.dungeons.contains_key(&A));
        }
        "Primordial Gnawer" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            t.check(t.last(y), Battlefield);
        }
        "Prismari Pledgemage" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.hit(x);
            assert!(t.hp(B) < 38);
        }
        "Profaner of the Dead" => {
            let y = t.add(db, A, "Rumbling Baloth", Battlefield);
            let z = t.add(db, B, "Runeclaw Bear", Battlefield);
            t.prefer = "Rumbling Baloth";
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Graveyard);
            t.check(t.last(z), Hand);
        }
        "Proft, Consulting Detective" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Opt", Hand);
            t.free(q);
            assert_eq!(t.va(x), 1);
            assert_eq!(t.hand(A), 2);
        }
        "Protean Thaumaturge" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            let v = t.add(db, A, "Glorious Anthem", Hand);
            t.cast(v);
            t.pt(x, 5, 5);
        }
        "Protection Racket" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            t.up();
            t.check(t.last(y), Exile);
            assert_eq!(t.hp(B), 38);
        }
        "Psychic Possession" => {
            let q = t.add(db, A, n, Hand);
            t.spell(q, P(B));
            let x = t.last(q);
            t.phase(B, Step::Main1);
            assert_eq!(t.hand(A), 1);
        }
        "Psychic Surgery" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Evolving Wilds", Battlefield);
            t.phase(B, Step::Main1);
            t.act(y);
            assert!(t.amount(B, Exile) == 1);
        }
        "Puca's Mischief" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Memnite", Battlefield);
            t.aim = O(y);
            t.up();
            assert!(t.g.obj(y).controller == B);
            assert!(t.g.obj(z).controller == A);
        }
        "Pull of the Mist Moon" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            let q = t.add(db, A, n, Hand);
            t.kick(q);
            let x = t.last(q);
            t.check(t.last(z), Exile);
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
        }
        "Purifying Dragon" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Walking Corpse", Battlefield);
            t.group(&[x]);
            t.check(t.last(z), Graveyard);
        }
        "Putrefying Rotboar" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            t.group(&[x]);
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
        }
        "Pyreswipe Hawk" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Bonesplitter", Battlefield);
            let y = t.add(db, A, "Colossal Dreadmaw", Hand);
            t.cast(y);
            assert!(t.g.obj(z).controller == A);
            let p = t.pow(x);
            t.group(&[x]);
            assert!(t.pow(x) == p + 1);
        }
        "Pyrewood Gearhulk" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.pt(y, 4, 4);
            t.has(y, "Vigilance");
            t.has(y, "Menace");
        }
        "Pyroclast Consul" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Air Elemental", Library);
            let m = t.add(db, A, "Memnite", Battlefield);
            t.up();
            t.check(t.last(m), Graveyard);
        }
        "Pyrogoyf" => {
            let y = t.add(db, A, "Memnite", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hp(B), 38);
        }
        "Pyromancer Ascension" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Shock", Graveyard);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.va(x), 2);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::SpellCopied { .. })));
            assert_eq!(t.hp(B), 32);
        }
        "Quest for Renewal" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let d = t.add(db, A, "Wind Drake", Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            let v = t.add(db, A, "Elite Vanguard", Battlefield);
            t.group(&[y, d, m, v]);
            assert_eq!(t.va(x), 4);
            t.phase(B, Step::Main1);
            t.tap(y, false);
            t.tap(d, false);
            t.tap(m, false);
            t.tap(v, false);
        }
        "Quest for the Nihil Stone" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            let z = t.add(db, B, "Forest", Hand);
            let u = t.add(db, A, "Mind Rot", Hand);
            t.spell(u, P(B));
            assert_eq!(t.va(x), 2);
            t.phase(B, Step::Main1);
            assert_eq!(t.hp(B), 35);
        }
        "Racketeer Boss" => {
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
            t.cast(y);
            let q = t.tokens("Treasure", 1);
        }
        "Rageform" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let y = t.g.obj(x).attached_to.unwrap();
            assert!(t.g.is_face_down(y));
            t.has(y, "DoubleStrike");
        }
        "Rakdos the Defiler" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::Sacrificed { .. })));
            assert!(t.g.battlefield.len() == 15);
        }
        "Ramses, Assassin Lord" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            t.until(|g| matches!(g.pending(), Decision::GameOver { .. }));
            assert!(t.g.player(B).lost);
        }
        "Ranar the Ever-Watchful" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, A, "Swords to Plowshares", Hand);
            t.spell(y, O(z));
            t.check(t.last(z), Exile);
            let q = t.tokens("Spirit", 1);
        }
        "Rangers' Aetherhive" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Greenbelt Guardian", Battlefield);
            let a = t
                .legal(y)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { index: 1, .. }))
                .unwrap();
            t.run(a);
            let q = t.tokens("Thopter", 1);
        }
        "Rankle, Master of Pranks" => {
            let x = t.add(db, A, n, Battlefield);
            t.count = Some(1);
            t.hit(x);
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.hand(B), 1);
            assert_eq!(t.hp(A), 39);
        }
        "Rapid Augmenter" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Memnite", Hand);
            t.cast(q);
            let m = t.last(q);
            t.has(m, "Haste");
            let y = t.add(db, A, "Raise the Alarm", Hand);
            t.cast(y);
            assert_eq!(t.va(x), 2);
        }
        "Rattleback Apothecary" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.has(x, "Menace");
        }
        "Raubahn, Bull of Ala Mhigo" => {
            let x = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Bonesplitter", Battlefield);
            t.group(&[x]);
            assert!(t.g.obj(a).attached_to == Some(x));
        }
        "Raven of Fell Omens" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.hp(B), 35);
            assert_eq!(t.hp(A), 41);
        }
        "Raving Dead" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.hp(B), 19);
        }
        "Razor Demon" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.hand(B) + t.armed(B) > 0);
        }
        "Reaper of Sheoldred" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, O(x));
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 1);
        }
        "Recycle" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            assert_eq!(t.hand(A), 1);
        }
        "Relentless Dead" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Walking Corpse", Graveyard);
            t.count = Some(2);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            t.check(t.last(x), Hand);
            t.check(t.last(y), Battlefield);
        }
        "Relic Putrescence" => {
            let m = t.add(db, A, "Memnite", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(m));
            let x = t.last(q);
            t.group(&[m]);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 1);
        }
        "Relic Seeker" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Bonesplitter", Library);
            t.hit(x);
            t.check(t.last(y), Hand);
            assert_eq!(t.va(x), 1);
        }
        "Renegade Doppelganger" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Rumbling Baloth", Hand);
            t.free(q);
            t.pt(x, 4, 4);
        }
        "Repurposed Enforcer" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.group(&[x]);
            let q = t.tokens("Jace", 1);
            t.ctr(q[0], 2);
        }
        "Resolute Archangel" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hp(A), 20);
        }
        "Resolute Veggiesaur" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Clown Car", Hand);
            t.cast_x(y, 3);
            assert_eq!(t.va(x), 1);
        }
        "Resourceful Collector" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            t.end();
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
            t.next();
            assert!(t.can(t.last(y)));
        }
        "Revel in Riches" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(z));
            let q = t.tokens("Treasure", 1);
        }
        "Richlau, Headmaster" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Memnite", Graveyard);
            t.end();
            t.check(t.last(y), Library);
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
            assert!(t.g.player(A).library[29] == t.last(y));
        }
        "Riku of Two Reflections" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.hp(B), 36);
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.free(q);
            let q = t.tokens("Bear", 1);
        }
        "Rilsa Rael, Kingpin" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.aim = O(y);
            t.group(&[y]);
            t.has(y, "Deathtouch");
        }
        "Rings of Brighthearth" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Prodigal Sorcerer", Battlefield);
            let ac=t.legal(y).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets.iter().flatten().any(|&v|v==P(B)))).unwrap();
            t.run(ac);
            assert_eq!(t.hp(B), 38);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::AbilityCopied { .. })));
        }
        "Ringwraiths" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.pt(z, 1, 1);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            let v = t.add(db, A, "Birthday Escape", Hand);
            t.cast(v);
            t.check(t.last(x), Hand);
        }
        "Rip, Spawn Hunter" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            t.hit(x);
            t.check(t.last(y), Hand);
        }
        "River Song's Diary" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Shock", Hand);
            t.spell(y, P(B));
            t.check(t.last(y), Exile);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.up();
            assert_eq!(t.hp(B), 30);
        }
        "Roar of Resistance" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.group(&[y]);
            assert_eq!(t.pow(y), 4);
        }
        "Ronom Serpent" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(x), Graveyard);
        }
        "Roots of Life" => {
            let z = t.add(db, B, "Island", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.phase(B, Step::Main1);
            let a = t.g.legal_mana_actions(B, &|v| v == z)[0].clone();
            t.run(a);
            assert_eq!(t.hp(A), 41);
        }
        "Rot-Tide Gargantua" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.prefer = "Runeclaw Bear";
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Graveyard);
            t.check(t.last(z), Graveyard);
        }
        "Roughshod Duo" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, "Rumbling Baloth", Hand);
            t.free(q);
            t.pt(y, 3, 3);
            t.has(y, "Trample");
        }
        "Roving Actuator" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, A, "Shock", Graveyard);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            t.aim = O(z);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Exile);
            assert_eq!(t.hp(A), 38);
        }
        "Rowen" => {
            let x = t.add(db, A, n, Battlefield);
            t.next();
            assert_eq!(t.hand(A), 2);
        }
        "Roxanne, Starfall Savant" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.all_tokens(A).len(), 1);
            assert_eq!(t.hp(B), 38);
            let y = t.all_tokens(A)[0];
            t.tap(y, true);
            t.next();
            t.mana(y);
            assert_eq!(t.g.player(A).pool.total(), 2);
        }
        "Ruin Grinder" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            let z = t.add(db, B, "Runeclaw Bear", Hand);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert_eq!(t.hand(A), 7);
            assert_eq!(t.hand(B), 7);
        }
        "Saheeli, Consul of Oversight" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Opt", Hand);
            t.free(q);
            let q = t.add(db, A, "Opt", Hand);
            t.free(q);
            let q = t.tokens("Thopter", 1);
        }
        "Sahir, Visitor in Darkness" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            assert_eq!(t.hp(A), 39);
            assert_eq!(t.va(x), 2);
            assert_eq!(t.hand(A), 1);
        }
        "Sanctifier en-Vec" => {
            let y = t.add(db, A, "Shock", Graveyard);
            let z = t.add(db, B, "Walking Corpse", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
            t.check(t.last(z), Exile);
        }
        "Sanctum of All" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Northern Air Temple", Library);
            t.up();
            t.check(t.last(y), Battlefield);
            assert!(t.events.iter().any(|e| matches!(e, Event::Shuffled { .. })));
        }
        "Sapling of Colfenor" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Elite Vanguard", Library);
            t.group(&[x]);
            t.check(t.last(y), Hand);
            assert_eq!(t.hp(A), 39);
        }
        "Sarkhan's Unsealing" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Rumbling Baloth", Hand);
            t.free(q);
            assert_eq!(t.hp(B), 36);
            let y = t.add(db, A, "Ancient Silver Dragon", Hand);
            t.cast(y);
            assert_eq!(t.hp(B), 32);
        }
        "Sauron, Dino Devotee" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.count = Some(1);
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(y), 1);
            assert!(t.kind(y, "Dinosaur"));
            t.pt(y, 5, 5);
            t.next();let z=t.add(db,A,BEAR,Battlefield);t.aim=O(z);t.group(&[x]);assert!(t.kind(z,"Dinosaur"));t.pt(z,5,5);
        }
        "Sauron, the Dark Lord" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            t.phase(B, Step::Main1);
            t.cast(y);
            let q = t.tokens("Army", 1);
            t.ctr(q[0], 1);
        }
        "Scalar Scholar" => {
            let y = t.add(db, A, "Fireball", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
        }
        "Scalesoul Gnome" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Memnite", Library);
            t.hit(x);
            t.check(t.last(y), Battlefield);
        }
        "Scourge of the Skyclaves" => {
            let q = t.add(db, A, n, Hand);
            t.kick(q);
            let x = t.last(q);
            assert_eq!(t.hp(A), 20);
            assert_eq!(t.hp(B), 20);
        }
        "Scouring Swarm" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Evolving Wilds", Battlefield);
            t.act(y);
            let q = t.tokens("Insect", 1);
            t.tap(q[0], true);
        }
        "Scrabbling Skullcrab" => {
            let x = t.add(db, A, n, Battlefield);
            let v = t.add(db, A, "Glorious Anthem", Hand);
            t.cast(v);
            assert_eq!(t.lib(B), 28);
        }
        "Scrounging Bandar" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(x), 2);
            t.count = Some(2);
            t.up();
            assert_eq!(t.va(y), 2);
            assert_eq!(t.va(x), 0);
        }
        "Sea Serpent" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(x), Graveyard);
        }
        "Seasoned Dungeoneer" => {
            let v = t.add(db, A, "Prodigal Sorcerer", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.aim = O(v);
            t.group(&[v]);
            assert!(t.events.iter().any(|e| matches!(e, Event::Explored { .. })));
        }
        "Second Chance" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            t.check(t.last(x), Graveyard);
            let a = t.g.turn;
            t.end();
            t.phase(A, Step::Main1);
            assert!(t.g.turn == a + 1);
        }
        "Secret Invasion" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            let q = t.add(db, A, n, Hand);
            t.spell(q, O(y));
            let x = t.last(q);
            t.check(t.last(z), Exile);
            t.pt(y, 4, 4);
        }
        "Seluma, Light of Aysen" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Serra Angel", Graveyard);
            t.hit(x);
            t.check(t.last(y), Battlefield);
        }
        "Sengir, the Dark Baron" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            assert_eq!(t.va(x), 2);
        }
        "Sentry Bot" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, B, "Memnite", Battlefield);
            let u = t.add(db, B, "Runeclaw Bear", Battlefield);
            t.until(|g| g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.run(Action::DeclareAttackers {
                attackers: vec![(z, P(A)), (y, P(A)), (u, P(A))],
            });
            t.submit(Action::Pass);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 3);
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.va(x), 1);
        }
        "Serendib Djinn" => {
            let x = t.add(db, A, n, Battlefield);
            t.prefer = "Island";
            t.up();
            assert_eq!(t.hp(A), 37);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::Sacrificed { .. })));
        }
        "Shadow Puppeteers" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Faerie", 2);
            t.next();
            t.group(&[x]);
            t.pt(x, 4, 4);
            assert!(t.kind(x, "Dragon"));
        }
        "Shadowgrange Archfiend" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Graveyard);
            assert_eq!(t.hp(A), 44);
            t.still(y);
        }
        "Shadrix Silverquill" => {
            let x = t.add(db, A, n, Battlefield);
            t.all = true;
            t.count = Some(0);
            t.phase(A, Step::BeginCombat);
            assert!(t.events.iter().any(|e| matches!(e, Event::Drew { .. })));
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::TokenCreated { .. })));
        }
        "Shah of Naar Isle" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.count = Some(3);
            t.up();
            assert_eq!(t.hand(B), 4);
        }
        "Shaper Parasite" => {
            let x = t.add(db, A, n, Hand);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            t.flip(x);
            t.pt(z, 6, 2);
        }
        "Shelob, Child of Ungoliant" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            t.block(z, x);
            t.phase(A, Step::Main2);
            let q = t.tokens("Food", 1);
        }
        "Shivan Sand-Mage" => {
            let y = t.add(db, A, "Ancestral Vision", Hand);
            t.act(y);
            t.aim = O(t.last(y));
            t.count = Some(0);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.va(t.last(y)) == 2);
        }
        "Shredder, Shadow Master" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert!(t.hp(B) == (40 - t.pow(x)) / 2);
        }
        "Sidar Jabari of Zhalfir" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "White Knight", Graveyard);
            t.hit(x);
            t.check(t.last(y), Battlefield);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::Discarded { .. })));
            assert!(t.events.iter().any(|e| matches!(e, Event::Drew { .. })));
        }
        "Sidisi, Undead Vizier" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Graveyard);
            assert_eq!(t.hand(A), 1);
            assert!(t.events.iter().any(|e| matches!(e, Event::Shuffled { .. })));
        }
        "Sigarda's Vanguard" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.has(y, "DoubleStrike");
            t.next();assert!(!t.kw(y,"DoubleStrike"));t.group(&[x]);t.has(y,"DoubleStrike");
        }
        "Sigardian Zealot" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.phase(A, Step::BeginCombat);
            t.has(y, "Vigilance");
            assert!(t.pow(y) > 2);
        }
        "Silver Surfer, Galactus's Herald" => {
            let y = t.add(db, A, "Galactus, Devourer of Worlds", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Hand);
        }
        "Sin Prodder" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            t.up();
            t.check(t.last(y), Hand);
        }
        "Sin, Spira's Punishment" => {
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
            let q = t.tokens("Bear", 1);
            t.tap(q[0], true);
            t.next();let z=t.add(db,A,BEAR,Graveyard);t.group(&[x]);t.check(t.last(z),Exile);t.tokens("Bear",2);
        }
        "Skeletal Swarming" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            t.end();
            let q = t.tokens("Skeleton", 2);
        }
        "Skirk Drill Sergeant" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Raging Goblin", Library);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            t.check(t.last(y), Battlefield);
        }
        "Skull Skaab" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.prefer = "Runeclaw Bear";
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Graveyard);
            let q = t.tokens("Zombie", 1);
        }
        "Skullpiercer Gnat" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Runeclaw Bear", Hand);
            t.hit(x);
            assert!(!t.g.perpetual_effects_on(t.last(z)).is_empty());
        }
        "Skullsnap Nuisance" => {
            let x = t.add(db, A, n, Battlefield);
            let v = t.add(db, A, "Glorious Anthem", Hand);
            t.cast(v);
            assert!(t.events.iter().any(|e| matches!(e, Event::Scried { .. })));
        }
        "Skyclave Squid" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Hand);
            t.land(f);
            t.hit(x);
            assert!(t.hp(B) < 40);
        }
        "Skyline Savior" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.prefer = "Runeclaw Bear";
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Hand);
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
        }
        "Sleuth Instructor" => {
            let x = t.add(db, A, n, Hand);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            t.flip(x);
            t.check(t.last(y), Battlefield);
            assert!(t.g.is_face_down(t.last(y)));
        }
        "Slinza, the Spiked Stampede" => {
            let z = t.add(db, B, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Graveyard);
            assert!(t.events.iter().any(|e| matches!(e, Event::Fought { .. })));
        }
        "Slipstream Serpent" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(x), Graveyard);
        }
        "Soaring Lightbringer" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            let q = t.tokens("Glimmer", 1);
            t.tap(q[0], true);
        }
        "Solitary Confinement" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            t.check(t.last(x), Graveyard);
        }
        "Somberwald Beastmaster" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Beast", 2);
            let q = t.tokens("Wolf", 1);
            t.has(q[0], "Deathtouch");
        }
        "Sontaran General" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x, y, m]);
            assert!(!t.blocks(x, z));
        }
        "Space Marine Scout" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.events.iter().any(|e| matches!(e, Event::Shuffled { .. })));
            assert_eq!(t.lib(A), 29);
        }
        "Sparkshaper Visionary" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Jace Beleren", Hand);
            t.cast(y);
            let y = t.last(y);
            t.next();
            t.phase(A, Step::BeginCombat);
            t.pt(y, 3, 3);
            t.has(y, "Flying");
            t.hit(y);
            assert!(t.events.iter().any(|e| matches!(e, Event::Scried { .. })));
        }
        "Specimen Freighter" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.all = true;
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Hand);
            t.check(t.last(z), Hand);
            t.next();std::sync::Arc::make_mut(&mut t.g.objects[x.0 as usize]).counters.insert(mtg_engine::card::CounterKind::Named("CHARGE".into()),9);t.g.refresh();let l=t.lib(B);t.group(&[x]);assert_eq!(t.lib(B),l-4);
        }
        "Spectacle of Destruction" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, A, "Runeclaw Bear", Library);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            assert_eq!(t.va(x), 1);
            t.up();
            assert_eq!(t.va(x), 0);
            t.check(t.last(z), Hand);
        }
        "Spellweaver Helix" => {
            t.prefer = "stop";
            let y = t.add(db, A, "Divination", Graveyard);
            let z = t.add(db, A, "Mind Rot", Graveyard);
            let u = t.add(db, B, "Runeclaw Bear", Hand);
            t.all = true;
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
            t.check(t.last(z), Exile);
            t.all = false;
            let q = t.add(db, A, "Divination", Hand);
            t.free(q);
            t.check(t.last(u), Graveyard);
        }
        "Sphinx Ambassador" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Library);
            t.prefer = "Runeclaw Bear";
            t.group(&[x]);
            t.until(|g| matches!(g.pending(), Decision::NameCard { player: B, .. }));
            let mut u = t.clone();
            u.run(Action::NameCard { name: BEAR.into() });
            u.check(y, Library);
            t.run(Action::NameCard { name: F.into() });
            t.check(t.last(y), Battlefield);
            assert!(t.g.obj(t.last(y)).controller == A);
        }
        "Sphinx of Clear Skies" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.lib(A), 25);
            assert!(t.hand(A) + t.amount(A, Graveyard) == 5);
        }
        "Spiders-Man, Heroic Horde" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let x = t.add(db, A, n, Hand);
            t.hit(y);
            let a = t
                .legal(x)
                .into_iter()
                .filter(|v| matches!(v, Action::Cast { .. }))
                .last()
                .unwrap();
            t.run(a);
            t.check(t.last(y), Hand);
            assert_eq!(t.hp(A), 43);
            let q = t.tokens("Spider", 2);
        }
        "Spinneret and Spiderling" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Giant Spider", Battlefield);
            let z = t.add(db, A, "Giant Spider", Battlefield);
            t.group(&[x, y, z]);
            assert_eq!(t.va(x), 1);
        }
        "Splinter & Leo, Father & Son" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.count = Some(1);
            t.aim = P(A);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(y), 1);
            t.next();t.count=Some(0);let v=t.add(db,A,n,Hand);t.cast(v);t.token("Mutant",2,2);
        }
        "Springjack Knight" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Rumbling Baloth", Library);
            t.group(&[x]);
            t.has(x, "DoubleStrike");
        }
        "Stalwart Speartail" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Colossal Dreadmaw", Battlefield);
            t.group(&[x]);
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
            assert_eq!(t.g.obj(y).damage, 1);
        }
        "Star Pupil" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(x), 1);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert_eq!(t.va(y), 1);
        }
        "Starving Revenant" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hand(A), 2);
            assert_eq!(t.hp(A), 34);
            assert!(t.events.iter().any(|e| matches!(e, Event::Scried { .. })));
        }
        "Static Prison" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Exile);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 2);
            t.yes = false;
            t.next();
            t.check(t.last(x), Graveyard);
            t.check(t.last(z), Battlefield);
        }
        "Steelclad Spirit" => {
            let x = t.add(db, A, n, Battlefield);
            let v = t.add(db, A, "Glorious Anthem", Hand);
            t.cast(v);
            t.hit(x);
            assert!(t.hp(B) < 40);
        }
        "Stitched Assistant" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.prefer = "Runeclaw Bear";
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Graveyard);
            assert!(t.events.iter().any(|e| matches!(e, Event::Scried { .. })));
            assert_eq!(t.hand(A), 1);
        }
        "Storm Herald" => {
            let y = t.add(db, A, "Pacifism", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Battlefield);
            t.end();
            t.check(t.last(y), Exile);
        }
        "Storm, Force of Nature" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            t.hit(x);
            let p = t.hp(B);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert!(t.hp(B) == p - 4);
        }
        "Storvald, Frost Giant Jarl" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.count = Some(1);
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.pt(y, 1, 1);
            t.next();t.pt(y,2,2);t.group(&[x]);t.pt(y,1,1);
        }
        "Strength-Testing Hammer" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.equip(x, y);
            t.group(&[y]);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::DiceRolled { .. })));
            assert!(t.pow(y) > 2);
            assert_eq!(t.hand(A), 1);
        }
        "Strict Proctor" => {
            let x = t.add(db, A, n, Battlefield);
            t.yes = false;
            let y = t.add(db, A, "Elvish Visionary", Hand);
            t.cast(y);
            assert_eq!(t.hand(A), 0);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::UnlessCostPaid { .. })));
        }
        "Stubborn Burrowfiend" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, A, "Runeclaw Bear", Library);
            let p = t.pow(x);
            t.act(x);
            t.check(t.last(z), Graveyard);
            assert!(t.pow(x) == p + 1);
        }
        "Sulfuric Vortex" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            assert_eq!(t.hp(A), 38);
            assert_eq!(t.hp(B), 38);
        }
        "Summoner's Egg" => {
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            t.check(t.last(y), Battlefield);
        }
        "Sunbird's Invocation" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let q = t.add(db, A, "Rumbling Baloth", Hand);
            t.free(q);
            t.check(t.last(y), Battlefield);
        }
        "Suppressor Skyguard" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.enemy(z);
            t.phase(B, Step::Main2);
            assert_eq!(t.hp(A), 40);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::DamagePrevented { .. })));
        }
        "Suq'Ata Assassin" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.g.player(B).counters.values().sum::<i32>(), 1);
        }
        "Swamp Mosquito" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.g.player(B).counters.values().sum::<i32>(), 1);
        }
        "Swindler's Scheme" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            let z = t.add(db, A, "Memnite", Library);
            t.phase(B, Step::Main1);
            t.cast(y);
            t.check(t.last(y), Graveyard);
            t.check(t.last(z), Battlefield);
        }
        "Swooping Pteranodon" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.g.obj(z).controller == A);
            t.has(z, "Haste");
            t.has(z, "Flying");
            t.end();
            assert_eq!(t.g.obj(z).damage, 3);
        }
        "Sword of Once and Future" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, A, "Shock", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.equip(x, y);
            t.hit(y);
            assert!(t.events.iter().any(|e| matches!(e, Event::Scried { .. })));
            t.check(t.last(z), Exile);
            assert_eq!(t.hp(B), 34);
        }
        "Sword of Wealth and Power" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.equip(x, y);
            t.hit(y);
            let q = t.tokens("Treasure", 1);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.hp(B), 32);
        }
        "Synod Centurion" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(x), Graveyard);
        }
        "T'Pring, Never Parted" => {
            let y = t.add(db, A, "Rumbling Baloth", Battlefield);
            let z = t.add(db, B, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.events.iter().any(|e| matches!(e, Event::Fought { .. })));
            t.check(t.last(z), Graveyard);
            assert_eq!(t.hand(A), 1);
        }
        "Tablet of the Guilds" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.hp(A), 41);
        }
        "Taborax, Hope's Demise" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Mother of Runes", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            assert_eq!(t.va(x), 1);
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.hp(A), 39);
        }
        "Taigam, Master Opportunist" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            t.cast(y);
            t.check(t.last(y), Exile);
            assert!(t.va(t.last(y)) == 4);
            let q = t.tokens("Bear", 1);
        }
        "Tajic, Legion's Valor" => {
            let x = t.add(db, A, n, Battlefield);
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.va(x), 1);
            assert!(t.armed(A) == 2);
        }
        "Talion, the Kindly Lord" => {
            t.count = Some(2);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            t.phase(B, Step::Main1);
            t.cast(y);
            assert_eq!(t.hp(B), 38);
            assert_eq!(t.hand(A), 1);
        }
        "Talruum Champion" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "White Knight", Battlefield);
            t.group(&[x]);
            t.block(z, x);
            assert!(!t.kw(z, "FirstStrike"));
        }
        "Tamiyo, Upriser Crowned" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::BecameMonarch { .. })));
            t.enemy(z);
            t.phase(B, Step::End);
            assert_eq!(t.va(z), 1);
        }
        "Tangle Asp" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            t.block(z, x);
            t.phase(A, Step::Main2);
            t.check(t.last(z), Graveyard);
        }
        "Taster of Wares" => {
            let z = t.add(db, B, "Shock", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Exile);
            assert!(t.can(t.last(z)));
        }
        "Tataru Taru" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.hand(B), 1);
            let q = t.tokens("Treasure", 1);
            t.tap(q[0], true);
        }
        "Teapot Slinger" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Rumbling Baloth", Hand);
            t.free(q);
            assert_eq!(t.hp(B), 38);
        }
        "Teferi's Imp" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            t.up();
            t.check(t.last(y), Graveyard);
            t.next();
            assert_eq!(t.hand(A), 3);
        }
        "Tell Me What You See" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hand(A), 1);
        }
        "Tempting Contract" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            let q = t.tokens("Treasure", 1);
            assert!(t.all_tokens(B).len() == 1);
        }
        "Temur War Shaman" => {
            let y = t.add(db, A, "Rumbling Baloth", Library);
            let z = t.add(db, B, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Battlefield);
            let y = t.last(y);
            assert!(t.g.is_face_down(y));
            t.act(y);
            assert!(t.events.iter().any(|e| matches!(e, Event::Fought { .. })));
            t.check(t.last(z), Graveyard);
        }
        "Tenuous Truce" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.spell(q, P(B));
            let x = t.last(q);
            t.phase(B, Step::End);
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.hand(B), 2);
            t.group(&[y]);
            t.check(t.last(x), Graveyard);
        }
        "Tephraderm" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, O(x));
            assert_eq!(t.hp(A), 38);
            assert_eq!(t.g.obj(x).damage, 2);
        }
        "Terastodon" => {
            t.all = true;
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Elephant", 3);
        }
        "Territorial Hellkite" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
            assert!(t
                .g
                .clone()
                .submit(A, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
            t.hit(x);
            t.next();
            t.phase(A, Step::BeginCombat);
            t.tap(x, true);
            t.next();
            t.phase(A, Step::BeginCombat);
            t.tap(x, false);
        }
        "Test of Endurance" => {
            let x = t.add(db, A, n, Battlefield);
            t.phase(B, Step::Main1);
            t.until(|g| matches!(g.pending(), Decision::GameOver { .. }));
            assert!(t.g.player(B).lost);
        }
        "Tethered Griffin" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(x), Graveyard);
        }
        "Tetsuo, Imperial Champion" => {
            let x = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Bonesplitter", Battlefield);
            t.equip(a, x);
            t.count = Some(0);
            t.group(&[x]);
            assert_eq!(t.hp(B), 39);
        }
        "Teyo, Diamondblade Mage" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(y), 1);
            t.has(y, "Deathtouch");
        }
        "Teyo, Lightshield Expert" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(y), 1);
            t.has(y, "Hexproof");
        }
        "The Cheese Stands Alone" => {
            let x = t.add(db, A, n, Battlefield);
            t.until(|g| matches!(g.pending(), Decision::GameOver { .. }));
            assert!(t.g.player(B).lost);
        }
        "The Everforger" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            assert_eq!(t.all_tokens(A).len(), 1);
        }
        "The Fourth Doctor" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Memnite", Library);
            t.free(y);
            let q = t.tokens("Food", 1);
        }
        "The Fugitive Doctor" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Clue", 1);
            let y = t.add(db, A, "Shock", Graveyard);
            t.next();
            t.hit(x);
            assert!(t.can(t.last(y)));
        }
        "The Great Juggernaut" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            assert!(t.events.iter().any(|e| matches!(e, Event::Shuffled { .. })));
            assert!(t.amount(A, Exile) == 1);
            t.yes = false;
            t.up();
            t.check(t.last(x), Graveyard);
        }
        "The Master of Lake-town" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.lib(B), 28);
        }
        "The Master, Formed Anew" => {
            let y = t.add(db, A, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Exile);
            t.pt(x, 4, 4);
        }
        "The Ninth Doctor" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            t.next();
            assert!(
                t.events
                    .iter()
                    .filter(|e| matches!(
                        e,
                        Event::StepBegan {
                            step: Step::Upkeep,
                            active: A,
                            ..
                        }
                    ))
                    .count()
                    == 2
            );
        }
        "The Odd Acorn Gang" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert_eq!(t.hand(A), 1);
        }
        "The Rack" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.phase(B, Step::Main1);
            assert_eq!(t.hp(B), 37);
        }
        "The Rollercrusher Ride" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let x = t.add(db, A, n, Hand);
            t.aim = O(z);
            t.count = Some(4);
            t.cast_x(x, 4);
            t.check(t.last(z), Graveyard);
        }
        "The Ruinous Powers" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Library);
            let z = t.add(db, B, "Forest", Library);
            t.next();
            t.check(t.last(y), Exile);
            let y = t.last(y);
            t.free(y);
            assert_eq!(t.hp(B), 38);
        }
        "The Space Family Goblinson" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Clown Car", Hand);
            t.cast_x(y, 3);
            assert_eq!(t.va(x), 3);
            t.has(x, "Trample");
        }
        "The Vision" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.has(x, "DoubleStrike");
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.has(x, "Indestructible");
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.hand(A), 1);
        }
        "Thicket Basilisk" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            t.block(z, x);
            t.phase(A, Step::Main2);
            t.check(t.last(z), Graveyard);
        }
        "Thief of Existence" => {
            let z = t.add(db, B, "Bonesplitter", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Exile);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert_eq!(t.hand(B), 1);
        }
        "Thieving Amalgam" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Library);
            t.phase(B, Step::Main1);
            t.check(t.last(y), Battlefield);
            let y = t.last(y);
            assert!(t.g.is_face_down(y));
            t.next();
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            assert_eq!(t.hp(A), 42);
            assert_eq!(t.hp(B), 38);
        }
        "Thieving Aven" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Library);
            t.hit(x);
            t.check(t.last(y), Exile);
            let y = t.last(y);
            t.free(y);
            assert_eq!(t.va(x), 1);
        }
        "Thieving Skydiver" => {
            let z = t.add(db, B, "Bonesplitter", Battlefield);
            let x = t.add(db, A, n, Hand);
            let mut a = Action::cast(x, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.x = 1;
                choices.kicked = true
            };
            t.run(a);
            assert!(t.g.obj(z).controller == A);
            assert!(t.g.obj(z).attached_to == Some(t.last(x)));
        }
        "Thorna and Twigtooth" => {
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let u = t.add(db, A, "Forest", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(x), 2);
            t.next();
            t.group(&[x]);
            assert_eq!(t.va(x), 0);
            assert_eq!(t.hp(A), 42);
            assert_eq!(t.hp(B), 38);
            assert!(!t.g.perpetual_effects_on(t.last(y)).is_empty());
        }
        "Thoughtbound Phantasm" => {
            let x = t.add(db, A, n, Battlefield);
            let v = t.add(db, A, "Consider", Hand);
            t.cast(v);
            assert_eq!(t.va(x), 1);
        }
        "Three Dog, Galaxy News DJ" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, A, "Holy Strength", Hand);
            t.spell(z, O(x));
            t.group(&[x, y]);
            let q = t.tokens("Aura", 1);
            assert_eq!(t.pow(y), 3);
        }
        "Tifa, Martial Artist" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Ancient Silver Dragon", Battlefield);
            t.group(&[y]);
            t.group(&[y]);
            assert!(t.g.turn == 5);
        }
        "Tilonalli's Skinshifter" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Rumbling Baloth", Battlefield);
            t.aim = O(y);
            t.group(&[x, y]);
            t.pt(x, 4, 4);
        }
        "Tilonalli's Summoner" => {
            let x = t.add(db, A, n, Battlefield);
            t.count = Some(2);
            t.group(&[x]);
            let q = t.tokens("Elemental", 2);
        }
        "Tishana's Tidebinder" => {
            let y = t.add(db, A, "Prodigal Sorcerer", Battlefield);
            let a=t.legal(y).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets.iter().flatten().any(|&v|v==P(B)))).unwrap();
            t.submit(a);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hp(B), 40);
        }
        "Titania's Song" => {
            let a = t.add(db, A, "Bonesplitter", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.pt(a, 1, 1);
            let y = t.add(db, A, "Disenchant", Hand);
            t.spell(y, O(x));
            t.pt(a, 1, 1);
            t.phase(B, Step::Main1);
            assert!(!t.g.is_creature(a));
        }
        "Tolabow, Loch Rascal" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            let q = t.tokens("Otter", 1);
            t.has(q[0], "Prowess");
        }
        "Tolarian Contempt" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(z), 1);
            t.end();
            t.check(t.last(z), Library);
        }
        "Tolsimir, Midnight's Light" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Wolf", 1);
            t.pt(q[0], 5, 5);
            t.has(q[0], "Trample");
            let z=t.add(db,B,BEAR,Battlefield);t.next();t.aim=O(z);t.group(&[x,q[0]]);t.until(|g|matches!(g.pending(),Decision::DeclareBlockers{..}));assert!(t.g.clone().submit(B,Action::DeclareBlockers{blocks:vec![]}).is_err());
        }
        "Tomb Blade" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.hit(x);
            t.check(t.last(z), Graveyard);
        }
        "Toothy and Zndrsplt" => {
            let x = t.add(db, A, n, Battlefield);
            t.phase(A, Step::BeginCombat);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::CoinFlipped { .. })));
            let p = t.va(x);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert!(t.hand(A) == usize::try_from(p).unwrap());
            assert_eq!(p,t.events.iter().filter(|e|matches!(e,Event::CoinFlipped{won:true,..})).count()as i32);
        }
        "Toph, Earthbending Master" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Hand);
            t.land(f);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 1);
            let f = t.last(f);
            t.aim = O(f);
            t.group(&[x]);
            t.pt(f, 1, 1);
        }
        "Toph, Hardheaded Teacher" => {
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            let z = t.add(db, A, "Shock", Graveyard);
            t.aim = O(z);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Graveyard);
            t.check(t.last(z), Hand);
            let f = t.add(db, A, "Forest", Battlefield);
            t.aim = O(f);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            t.pt(f, 1, 1);
        }
        "Toph, the Blind Bandit" => {
            let f = t.add(db, A, "Forest", Battlefield);
            t.aim = O(f);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.pt(f, 2, 2);
            assert_eq!(t.pow(x), 2);
        }
        "Toph, the First Metalbender" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Battlefield);
            t.aim = O(f);
            t.end();
            t.pt(f, 2, 2);
        }
        "Tor Wauki the Younger" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.hp(B), 35);
            assert_eq!(t.hp(A), 42);
        }
        "Transwarp Hub" => {
            let y = t.add(db, A, "Memnite", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Hand);
            assert_eq!(t.lib(A), 26);
        }
        "Triumph of Saint Katherine" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            t.check(t.last(x), Library);
            assert_eq!(t.lib(A), 31);
        }
        "Trostani Discordant" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Soldier", 2);
            t.pt(q[0], 2, 2);
        }
        "Twilight Diviner" => {
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.events.iter().any(|e| matches!(e, Event::Scried { .. })));
            let z = t.add(db, A, "Reanimate", Hand);
            t.spell(z, O(y));
            let q = t.tokens("Bear", 1);
        }
        "Typhoid Mary, Fractured" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            assert!(t.hand(A) == 1 || t.hp(B) == 38 || t.all_tokens(A).len() == 1);
            for _ in 0..12{if !t.all_tokens(A).is_empty(){break;}t.next();t.group(&[x]);}assert!(t.all_tokens(A).iter().any(|&v|t.kind(v,"Treasure")));
        }
        "U.S.S. Discovery, at Black Alert" => {
            let y = t.add(db, A, "Memnite", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(y), Battlefield);
            t.next();std::sync::Arc::make_mut(&mut t.g.objects[x.0 as usize]).counters.insert(mtg_engine::card::CounterKind::Named("CHARGE".into()),6);t.g.refresh();let z=t.add(db,A,MEM,Library);t.group(&[x]);t.check(t.last(z),Battlefield);
        }
        "Uchuulon" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Runeclaw Bear", Graveyard);
            t.end();
            t.check(t.last(z), Exile);
            assert_eq!(t.all_tokens(A).len(), 1);
        }
        "Ultron, Artificial Malevolence" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Bonesplitter", Hand);
            t.free(q);
            let q = t.tokens("Robot", 1);
            t.pt(q[0], 2, 2);
        }
        "Umaro, Raging Yeti" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.phase(A, Step::BeginCombat);
            assert!(t.pow(y) == 5 || t.hand(A) == 4 || t.hp(B) == 35);
        }
        "Unbreakable Remnant" => {
            let x = t.add(db, A, n, Graveyard);
            let y = t.add(db, A, "Runeclaw Bear", Graveyard);
            let z = t.add(db, A, "Forest", Graveyard);
            t.free(x);
            assert!(!t.g.perpetual_effects_on(t.last(x)).is_empty());
        }
        "Unidentified Hovership" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Exile);
            let y = t.add(db, A, "Disenchant", Hand);
            t.spell(y, O(x));
            assert!(t.g.battlefield.iter().any(|&i| t.g.is_face_down(i)));
        }
        "Uugguu, the Omniplasm" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Scavenging Ooze", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            let q = t.tokens("Ooze", 2);
        }
        "Vadmir, New Blood" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.va(x), 1);
        }
        "Valgavoth, Harrower of Souls" => {
            let x = t.add(db, A, n, Battlefield);
            t.phase(B, Step::Main1);
            t.submit(Action::Pass);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.va(x), 1);
            assert_eq!(t.hand(A), 1);
        }
        "Vampire Scrivener" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Revitalize", Hand);
            t.cast(y);
            assert_eq!(t.va(x), 1);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(A));
            assert_eq!(t.va(x), 2);
        }
        "Vannifar, Evolved Enigma" => {
            let x = t.add(db, A, n, Battlefield);
            let m = t.add(db, A, "Memnite", Battlefield);
            t.count = Some(1);
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.va(m), 1);
        }
        "Varchild, Betrayer of Kjeldor" => {
            let x = t.add(db, A, n, Battlefield);
            t.hit(x);
            assert!(t.all_tokens(B).len() == 3);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            let q = t.tokens("Survivor", 3);
        }
        "Varis, Silverymoon Ranger" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Memnite", Hand);
            t.free(q);
            assert!(t.g.seat.dungeons.contains_key(&A));
            for _ in 0..3{t.next();let q=t.add(db,A,MEM,Hand);t.free(q);}t.token("Wolf",2,2);
        }
        "Venarian Gold" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let x = t.add(db, A, n, Hand);
            let mut a = Action::cast(x, vec![O(y)]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.x = 2
            };
            t.run(a);
            t.tap(y, true);
            assert_eq!(t.va(y), 2);
            t.up();
            assert_eq!(t.va(y), 1);
        }
        "Venerated Rotpriest" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Giant Growth", Hand);
            t.spell(q, O(x));
            assert_eq!(t.g.player(B).counters.values().sum::<i32>(), 1);
        }
        "Vengeful Warchief" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(A));
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(A));
            assert_eq!(t.va(x), 1);
        }
        "Venomous Dragonfly" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Wind Drake", Battlefield);
            t.group(&[x]);
            t.block(z, x);
            t.phase(A, Step::Main2);
            t.check(t.last(z), Graveyard);
        }
        "Venser, Corpse Puppet" => {
            let x = t.add(db, A, n, Battlefield);
            std::sync::Arc::make_mut(&mut t.g.objects[x.0 as usize])
                .counters
                .insert(mtg_engine::card::CounterKind::P1P1, 1);
            t.g.refresh();
            let y = t.add(db, A, "Contentious Plan", Hand);
            t.count = Some(0);
            t.cast(y);
            let q = t.tokens("Golem", 1);
        }
        "Verazol, the Split Current" => {
            let x = t.add(db, A, n, Hand);
            let mut a = Action::cast(x, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.x = 2
            };
            t.run(a);
            let x = t.last(x);
            assert_eq!(t.va(x), 4);
            let y = t.add(db, A, "Kavu Titan", Hand);
            t.kick(y);
            assert_eq!(t.va(x), 2);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::SpellCopied { .. })));
        }
        "Vesuvan Drifter" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Rumbling Baloth", Library);
            t.phase(A, Step::BeginCombat);
            t.pt(x, 4, 4);
            t.has(x, "Flying");
        }
        "Veteran's Armaments" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Elite Vanguard", Hand);
            t.cast(q);
            let v = t.last(q);
            assert!(t.g.obj(x).attached_to == Some(v));
            t.next();
            t.group(&[v]);
            assert_eq!(t.pow(v), 3);
            t.phase(B,Step::Main1);assert_eq!(t.pow(v),2);
        }
        "Vihaan, Goldwaker" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Strike It Rich", Hand);
            t.cast(y);
            let q = t.tokens("Treasure", 1);
            t.phase(A, Step::BeginCombat);
            t.pt(q[0], 3, 3);
        }
        "Vindictive Lich" => {
            let x = t.add(db, A, n, Battlefield);
            t.count = Some(2);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(x));
            assert_eq!(t.hp(B), 35);
        }
        "Vito, Fanatic of Aclazotz" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Evolving Wilds", Battlefield);
            t.act(y);
            assert_eq!(t.hp(A), 42);
            let z = t.add(db, A, "Evolving Wilds", Battlefield);
            t.act(z);
            assert_eq!(t.hp(B), 38);
            let u = t.add(db, A, "Evolving Wilds", Battlefield);
            t.act(u);
            let q = t.tokens("Demon", 1);
        }
        "Vizkopa Confessor" => {
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            t.count = Some(1);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hp(A), 39);
            t.check(t.last(y), Exile);
        }
        "Volatile Stormdrake" => {
            let z = t.add(db, B, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.g.obj(z).controller == A);
            assert!(t.g.obj(x).controller == B);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 2);
        }
        "Vona de Iedo, the Antifex" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Graveyard);
            t.check(t.last(y), Graveyard);
            t.held(A, "Rumbling Baloth");
        }
        "Vorinclex, Voice of Hunger" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Battlefield);
            t.mana(f);
            assert_eq!(t.g.player(A).pool.total(), 2);
        }
        "Vren, the Relentless" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(z));
            t.check(t.last(z), Exile);
            t.end();
            let q = t.tokens("Rat", 1);
        }
        "Vrestin, Menoptra Leader" => {
            let x = t.add(db, A, n, Hand);
            let mut a = Action::cast(x, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.x = 2
            };
            t.run(a);
            let x = t.last(x);
            assert_eq!(t.va(x), 2);
            let q = t.tokens("Insect", 2);
            let y = q[0];
            t.next();
            t.group(&[y]);
            assert_eq!(t.va(y), 1);
        }
        "Wan Shi Tong, Librarian" => {
            let x = t.add(db, A, n, Hand);
            let mut a = Action::cast(x, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.x = 2
            };
            t.run(a);
            let x = t.last(x);
            assert_eq!(t.va(x), 2);
            assert_eq!(t.hand(A), 1);
        }
        "Wand of Orcus" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.equip(x, y);
            t.group(&[y]);
            t.has(y, "Deathtouch");
            t.phase(A, Step::Main2);
            let q = t.tokens("Zombie", 2);
        }
        "Watcher of Hours" => {
            let x = t.add(db, A, n, Hand);
            t.act(x);
            t.up();
            assert!(t.events.iter().any(|e| matches!(e, Event::Scried { .. })));
        }
        "Wax-Wane Witness" => {
            let x = t.add(db, A, n, Battlefield);
            let p = t.pow(x);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(A));
            assert!(t.pow(x) == p + 1);
        }
        "Way of the Mentor" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Jace", 1);
            t.ctr(q[0], 5);
            let y = t.add(db, A, "Revitalize", Hand);
            t.cast(y);
            t.ctr(q[0], 6);
        }
        "Way of the Necromancer" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let q = t.tokens("Jace", 1);
            let z = q[0];
            assert_eq!(t.va(z), 2);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            assert_eq!(t.va(z), 3);
        }
        "Weapons Vendor" => {
            let a = t.add(db, A, "Bonesplitter", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hand(A), 1);
            t.phase(A, Step::BeginCombat);
            assert!(t.g.obj(a).attached_to == Some(x));
        }
        "Weeping Angel" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, "Runeclaw Bear", Hand);
            t.phase(B, Step::Main1);
            t.cast(y);
            assert!(!t.g.is_creature(x));
        }
        "Weftwalking" => {
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            let z = t.add(db, A, "Memnite", Graveyard);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hand(A), 7);
            assert!(t.events.iter().any(|e| matches!(e, Event::Shuffled { .. })));
        }
        "Well of Ideas" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.hand(A), 2);
            t.next();
            assert_eq!(t.hand(B), 2);
            assert_eq!(t.hand(A), 5);
        }
        "Widespread Panic" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            let f = t.add(db, A, "Evolving Wilds", Battlefield);
            t.act(f);
            t.check(t.last(y), Library);
        }
        "Widespread Thieving" => {
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            let z = t.add(db, A, "Lightning Helix", Hand);
            t.spell(z, P(B));
            let q = t.tokens("Treasure", 1);
            t.check(t.last(y), Battlefield);
        }
        "Wild Wasteland" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            t.next();
            t.check(t.last(y), Exile);
            assert!(t.can(t.last(y)));
            assert_eq!(t.hand(A), 0);
        }
        "Wildgrowth Archaic" => {
            let x = t.add(db, A, n, Battlefield);
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.cast(q);
            let b = t.last(q);
            assert_eq!(t.va(b), 1);
        }
        "Winter's Night" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Snow-Covered Forest", Battlefield);
            t.mana(f);
            assert_eq!(t.g.player(A).pool.total(), 2);
            t.next();
            t.tap(f, true);
        }
        "Winter, Cynical Opportunist" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            assert_eq!(t.lib(A), 27);
        }
        "Wiretapping" => {
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.next();
            assert_eq!(t.hand(A), 2);
        }
        "Witherscale Wurm" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.group(&[x]);
            t.block(z, x);
            t.has(z, "Wither");
        }
        "Wojek Investigator" => {
            let x = t.add(db, A, n, Battlefield);
            t.up();
            let q = t.tokens("Clue", 1);
        }
        "Wooden Stake" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let z = t.add(db, B, "Vampire Nighthawk", Battlefield);
            t.equip(x, y);
            t.group(&[y]);
            t.block(z, y);
            t.check(t.last(z), Graveyard);
        }
        "Woodvine Elemental" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Library);
            let p = t.pow(x);
            t.group(&[x]);
            assert!(t.pow(x) == p + 1);
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.hand(B), 1);
        }
        "Woolly Razorback" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert_eq!(t.va(x), 3);
            t.enemy(z);
            t.block(x, z);
            assert_eq!(t.va(x), 2);
        }
        "Wyll, Pact-Bound Duelist" => {
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            assert!(t.g.obj(z).controller == A);
            t.next();
            assert!(t.g.obj(z).controller == A);
            t.phase(B, Step::Upkeep);
            assert!(t.g.obj(z).controller == B);
        }
        "Xho Cai, Flickering Talon" => {
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.aim = O(y);
            let p = t.spell_mana();
            let q = t.add(db, A, "Divination", Hand);
            t.free(q);
            assert!(t.spell_mana() == p + 2);
            t.check(t.last(y), Battlefield);
            assert!(t.last(y) != y);
        }
        "Xira, the Golden Sting" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.group(&[x]);
            assert_eq!(t.va(y), 1);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            assert_eq!(t.hand(A), 1);
            let q = t.tokens("Insect", 1);
        }
        "Y'shtola Rhul" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            t.aim = O(y);
            t.end();
            t.check(t.last(y), Battlefield);
            assert!(t.last(y) != y);
        }
        "Ydwen Efreet" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.enemy(z);
            t.block(x, z);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, Event::CoinFlipped { .. })));
        }
        "Ygra, Eater of All" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            assert!(t.kind(y, "Food"));
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            assert_eq!(t.va(x), 2);
        }
        "Yotian Courier" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Shock", Library);
            t.group(&[x]);
            let q = t.tokens("Powerstone", 1);
            t.next();
            t.group(&[x]);
            t.check(t.last(y), Hand);
        }
        "Yume, Chronicler of Valor" => {
            let x = t.add(db, A, n, Battlefield);
            let mut u = t.clone();
            let y = u.add(db, A, BEAR, Hand);
            let mut a = Action::cast(y, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.assist = Some(B)
            };
            u.count = Some(0);
            u.run(a);
            u.hands(0, 0);
            let y = t.add(db, A, "Runeclaw Bear", Hand);
            let mut a = Action::cast(y, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.assist = Some(B)
            };
            t.count = Some(1);
            t.run(a);
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.hand(B), 1);
        }
        "Zealot il-Vec" => {
            let x = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, "Rumbling Baloth", Battlefield);
            t.aim = O(z);
            t.hit(x);
            assert_eq!(t.g.obj(z).damage, 1);
            assert_eq!(t.hp(B), 40);
        }
        "Zendikar Resurgent" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Battlefield);
            t.mana(f);
            assert_eq!(t.g.player(A).pool.total(), 2);
            let q = t.add(db, A, "Runeclaw Bear", Hand);
            t.free(q);
            assert_eq!(t.hand(A), 1);
        }
        "Zero, Incorporeal Sensate" => {
            let z = t.add(db, B, "Runeclaw Bear", Hand);
            let q = t.add(db, A, n, Hand);
            t.cast(q);
            let x = t.last(q);
            t.check(t.last(z), Exile);
            t.phase(B, Step::Main1);
            assert!(t.can(t.last(z)));
        }
        "Zhur-Taa Ancient" => {
            let x = t.add(db, A, n, Battlefield);
            let f = t.add(db, A, "Forest", Battlefield);
            t.mana(f);
            assert_eq!(t.g.player(A).pool.total(), 2);
        }
        "Zoyowa Lava-Tongue" => {
            let x = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Runeclaw Bear", Battlefield);
            let q = t.add(db, A, "Murder", Hand);
            t.spell(q, O(y));
            t.count = Some(2);
            t.end();
            assert_eq!(t.hp(B), 37);
        }
        "Zuko, Firebending Master" => {
            let x = t.add(db, A, n, Battlefield);
            t.phase(A, Step::BeginCombat);
            let q = t.add(db, A, "Shock", Hand);
            t.spell(q, P(B));
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 1);
            t.group(&[x]);
            assert_eq!(t.g.player(A).pool.total(), 1);
        }
        "Éomer of the Riddermark" => {
            let x = t.add(db, A, n, Battlefield);
            t.group(&[x]);
            let q = t.tokens("Soldier", 1);
        }
        _ => panic!("missing trigger test {n}"),
    }
}
