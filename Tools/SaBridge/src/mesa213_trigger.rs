//! Real cast, upkeep, combat, trigger and delayed resolution scenarios for batch 213.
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
        assert_eq!(self.g.player(A).pool.total(), 1);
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
    if n == "Near-Death Experience" {
        spec["players"][0]["life"] = json!(1);
    }
    if n == "Barren Glory" {
        spec["players"][0]["battlefield"] = json!([]);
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
    if matches!(
        n,
        "Support Skyforge"
            | "The Hourglass Coven"
            | "Jessie Zane, Fangbringer"
            | "Third Little Pig"
            | "Shoreline Scout"
            | "Thayan Evokers"
            | "Thendar, the Overminer"
            | "Ulder Ravengard, Marshal"
            | "Recruit Instructor"
            | "Raddic, Tal Zealot"
            | "Goblin Influx Array"
            | "Silverquill Silencer"
            | "Arms Scavenger"
    ) {
        use std::sync::{Arc, OnceLock};
        static INDEX: OnceLock<Arc<mtg_engine::db::CardLibrary>> = OnceLock::new();
        let index = INDEX
            .get_or_init(|| Arc::new(mtg_engine::db::CardLibrary::new(mtgb_sa::catalog_db(&[]))));
        t.g.name_index = Some(index.index.clone());
        t.g.card_library = Some(index.clone());
    }
    match n {
        "Adipose Offspring" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.token("Alien", 2, 2);
        }
        "Aegar, the Freezing Flame" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, V, Battlefield);
            let b = t.add(db, A, SH, Hand);
            t.spell(b, O(a));
            t.hands(1, 0);
        }
        "Angel of Salvation" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, P(B));
            t.life(40, 40);
        }
        "Cemetery Gatekeeper" => {
            let a = t.add(db, A, V, Graveyard);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.check(t.last(a), Exile);
            let a = t.add(db, A, MEM, Hand);
            t.cast(a);
            t.life(38, 40);
        }
        "Cemetery Protector" => {
            let a = t.add(db, A, V, Graveyard);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.check(t.last(a), Exile);
            let a = t.add(db, A, MEM, Hand);
            t.cast(a);
            t.token("Human", 1, 1);
        }
        "Cemetery Tampering" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.amount(A, Exile), 1);
            t.up();
            assert_eq!(t.amount(A, Graveyard), 3);
        }
        "Chakra Meditation" => {
            let a = t.add(db, A, SH, Graveyard);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.held(A, SH);
            t.spell(t.last(a), P(B));
            assert_eq!(t.lib(A), 29);
            t.hands(0, 0);
        }
        "Chaos Spewer" => {
            let a = t.add(db, A, BAL, Battlefield);
            t.yes = false;
            t.aim = O(a);
            t.prefer = BAL;
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.pt(a, 2, 2);
        }
        "Charismatic Conqueror" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, V, Hand);
            t.yes = false;
            t.phase(B, Step::Main1);
            t.cast(a);
            let z = t.token("Vampire", 1, 1);
            t.has(z, "Lifelink");
        }
        "Charitable Levy" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, AX, Hand);
            t.cast(a);
            t.ctr(c, 1);
            assert_eq!(t.spell_mana(), 2);
            let b = t.add(db, A, AX, Hand);
            t.cast(b);
            let d = t.add(db, A, AX, Hand);
            t.cast(d);
            t.dead(A, n);
            t.hands(1, 0);
        }
        "Cheering Crowd" => {
            let c = t.add(db, A, n, Battlefield);
            t.phase(B, Step::Main1);
            t.ctr(c, 1);
            assert_eq!(t.g.player(B).pool.total(), 1);
        }
        "Chromeshell Crab" => {
            let c = t.add(db, A, n, Hand);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, B, BAL, Battlefield);
            t.aim = O(a);
            t.flip(c);
            assert_eq!(t.g.obj(a).controller, B);
            assert_eq!(t.g.obj(b).controller, A);
        }
        "Citizen's Crowbar" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let z = t.token("Citizen", 2, 2);
            assert_eq!(t.g.obj(c).attached_to, Some(z));
            let b = t.add(db, A, BEAR, Battlefield);
            t.equip(c, b);
            t.pt(b, 3, 3);
        }
        "Angelic Aberration" => {
            let a = t.add(db, A, MEM, Battlefield);
            let b = t.add(db, A, V, Battlefield);
            t.count = Some(2);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(A, MEM);
            t.dead(A, V);
            for z in t.tokens("Angel", 2) {
                t.pt(z, 4, 4);
                t.has(z, "Flying")
            }
        }
        "Claim Jumper" => {
            for _ in 0..21 {
                t.add(db, B, I, Battlefield);
            }
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.lib(A), 28);
            assert_eq!(t.count(&t.g.battlefield, W), 7);
        }
        "Clone Crafter" => {
            let a = t.add(db, B, V, Library);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.held(A, V);
        }
        "Colfenor's Urn" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Battlefield);
            let b = t.add(db, A, "Doom Blade", Hand);
            t.spell(b, O(a));
            t.check(t.last(a), Exile);
        }
        "Combadge" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.count(&t.g.battlefield, n), 2);
            assert_eq!(t.all_tokens(A).len(), 1);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, V, Battlefield);
            let v = t.all_tokens(A)[0];
            let z =
                *t.g.battlefield
                    .iter()
                    .find(|&&x| t.name(x) == n && x != v)
                    .unwrap();
            t.equip(z, a);
            t.equip(v, b);
            let d = t.add(db, B, BAL, Battlefield);
            t.attack(a);
            assert!(!t.blocks(a, d));
        }
        "Commander Spock" => {
            let a = t.add(db, A, BEAR, Library);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.still(t.find(A, BEAR));
            t.next();
            let a = t.add(db, A, BAL, Library);
            t.attack(c);
            t.still(t.find(A, BAL));
        }
        "Concerted Effort" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, DRAKE, Battlefield);
            let b = t.add(db, A, BEAR, Battlefield);
            t.phase(B, Step::Upkeep);
            t.has(b, "Flying");
        }
        "Conquest Mission" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, AX, Hand);
            t.cast(a);
            t.ctr(c, 1);
            t.token("Borg", 1, 1);
        }
        "Contagious Vorrac" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.hands(1, 0);
            assert_eq!(t.lib(A), 29);
        }
        "Contract Hero" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.tokens("Treasure", 1);
            t.next();
            t.count = Some(0);
            t.attack(c);
            t.pt(c, 4, 3);
            t.tokens("Treasure", 0);
            t.phase(B, Step::Main1);
            t.pt(c, 2, 3);
        }
        "Coram, the Undertaker" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Library);
            let b = t.add(db, B, F, Library);
            t.attack(c);
            t.dead(A, BAL);
            t.dead(B, F);
            t.phase(A, Step::Main2);
            assert!(t.can(t.last(a)));
            t.pt(c, 4, 5);
        }
        "Anikthea, Hand of Erebos" => {
            let a = t.add(db, A, "Glorious Anthem", Graveyard);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.check(t.last(a), Exile);
            t.token("Zombie", 4, 4);
            t.next();
            let a = t.add(db, A, "Holy Strength", Graveyard);
            let b = t.add(db, A, "Glorious Anthem", Graveyard);
            t.aim = O(b);
            t.attack(c);
            t.check(t.last(b), Exile);
            t.tokens("Zombie", 2);
        }
        "Corpses of the Lost" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let z = t.token("Skeleton", 3, 2);
            t.has(z, "Haste");
        }
        "Corrupted Zendikon" => {
            let a = t.find(A, W);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            t.pt(a, 3, 3);
            let d = t.add(db, A, "Murder", Hand);
            t.spell(d, O(a));
            t.held(A, W);
        }
        "Cosmic Spider-Man" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Giant Spider", Battlefield);
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            for k in ["Flying", "FirstStrike", "Trample", "Lifelink", "Haste"] {
                t.has(a, k)
            }
        }
        "Court of Embereth" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.up();
            t.token("Knight", 3, 1);
            t.life(40, 39);
        }
        "Coveted Falcon" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let c = t.add(db, A, n, Hand);
            t.aim = O(a);
            let c = t.flip(c);
            assert_eq!(t.g.obj(a).controller, B);
            t.hands(1, 0);
            t.next();
            t.attack(c);
            assert_eq!(t.g.obj(a).controller, A);
        }
        "Crackling Drake" => {
            let a = t.add(db, A, SH, Graveyard);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.hands(1, 0);
            assert_eq!(t.pow(c), 1);
        }
        "Craig Boone, Novac Guard" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, B, V, Battlefield);
            t.yes = false;
            t.aim = O(b);
            t.group(&[a, c]);
            t.ctr(c, 2);
            t.dead(B, V);
        }
        "Crescendo of War" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BEAR, Battlefield);
            t.enemy(a);
            t.pt(a, 3, 2);
        }
        "Cruel Administrator" => {
            let c = t.add(db, A, n, Battlefield);
            t.attack(c);
            let a = t.token("Soldier", 2, 2);
            assert!(t.g.obj(a).token);
        }
        "Crystalline Giant" => {
            let c = t.add(db, A, n, Battlefield);
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.ctr(c, 1);
        }
        "Answered Prayers" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Hand);
            t.cast(a);
            t.life(41, 40);
            t.pt(c, 3, 3);
            t.has(c, "Flying");
            t.phase(B, Step::Main1);
            assert!(!t.g.is_creature(c));
        }
        "Crystalline Nautilus" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, G, Hand);
            t.spell(a, O(c));
            t.dead(A, n);
        }
        "Cult of the Waxing Moon" => {
            let c = t.add(db, A, n, Battlefield);
            db.add_custom_card("Name:Probe Human\nManaCost:1\nTypes:Creature Human\nPT:1/1\nA:AB$ SetState | Cost$ 1 | Mode$ Transform | Defined$ Self\nAlternateMode:DoubleFaced\nALTERNATE\nName:Probe Wolf\nManaCost:no cost\nTypes:Creature Wolf\nPT:2/2");
            let a = t.add(db, A, "Probe Human", Battlefield);
            t.act(a);
            t.token("Wolf", 2, 2);
        }
        "Curious Forager" => {
            let a = t.add(db, A, V, Graveyard);
            let b = t.add(db, A, SH, Graveyard);
            let d = t.add(db, A, SH, Graveyard);
            let e = t.add(db, A, SH, Graveyard);
            t.prefer = SH;
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.held(A, V);
            assert_eq!(t.amount(A, Exile), 3);
        }
        "Curse of Hospitality" => {
            let a = t.add(db, A, n, Hand);
            t.spell(a, P(B));
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, B, MEM, Library);
            t.attack(a);
            t.has(a, "Trample");
            t.phase(A, Step::Main2);
            t.check(t.last(b), Exile);
            assert!(t.can(t.last(b)));
        }
        "Curse of Oblivion" => {
            let c = t.add(db, A, n, Hand);
            let a = t.add(db, B, V, Graveyard);
            let b = t.add(db, B, SH, Graveyard);
            t.spell(c, P(B));
            t.phase(B, Step::Upkeep);
            assert_eq!(t.amount(B, Exile), 2);
        }
        "Curse of Obsession" => {
            let c = t.add(db, A, n, Hand);
            t.spell(c, P(B));
            t.phase(B, Step::Main1);
            t.hands(0, 3);
            t.phase(B, Step::End);
            t.hands(0, 0);
        }
        "Curse of Shallow Graves" => {
            let a = t.add(db, A, n, Hand);
            t.spell(a, P(B));
            let a = t.add(db, A, BEAR, Battlefield);
            t.attack(a);
            let z = t.token("Zombie", 2, 2);
            t.tap(z, true);
        }
        "Curse of Surveillance" => {
            let c = t.add(db, A, n, Hand);
            t.spell(c, P(B));
            t.phase(B, Step::Upkeep);
            t.hands(1, 0);
        }
        "Curse of Unbinding" => {
            let c = t.add(db, A, n, Hand);
            let a = t.add(db, B, BAL, Library);
            t.spell(c, P(B));
            t.phase(B, Step::Upkeep);
            t.still(t.find(A, BAL));
        }
        "Custodi Lich" => {
            let a = t.add(db, B, BEAR, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(B, BEAR);
            t.end();
            t.hands(1, 0);
        }
        "Anthem of Rakdos" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            t.attack(a);
            t.pt(a, 4, 2);
            t.life(38, 40);
            t.phase(A, Step::Main2);
            t.life(38, 32);
        }
        "Custodi Squire" => {
            let a = t.add(db, A, BEAR, Graveyard);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.held(A, BEAR);
        }
        "Dance of Many" => {
            let a = t.add(db, A, BAL, Battlefield);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.token("Beast", 4, 4);
            let b = t.add(db, A, "Disenchant", Hand);
            t.spell(b, O(c));
            t.tokens("Beast", 0);
        }
        "Darksteel Garrison" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.find(A, I);
            let b = t.add(db, A, BEAR, Battlefield);
            t.equip(c, a);
            t.has(a, "Indestructible");
            t.aim = O(b);
            t.mana(a);
            t.pt(b, 3, 3);
        }
        "Dazzling Sphinx" | "Gríma, Saruman's Footman" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, "Divination", Library);
            t.hit(c);
            t.hands(2, 0);
            t.dead(B, "Divination");
        }
        "Dead-Iron Sledge" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, B, BAL, Battlefield);
            t.equip(c, a);
            t.attack(a);
            t.block(b, a);
            t.dead(A, BEAR);
            t.dead(B, BAL);
        }
        "Deadbridge Chant" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.amount(A, Graveyard), 10);
            t.up();
            t.hands(1, 1);
            assert_eq!(t.amount(A, Graveyard), 9);
        }
        "Decimator Beetle" => {
            let a = t.add(db, A, BAL, Battlefield);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.pt(a, 3, 3);
            t.next();
            let b = t.add(db, B, V, Battlefield);
            t.aim = O(a);
            t.attack(c);
            t.pt(a, 4, 4);
            t.dead(B, V);
        }
        "Deep Gnome Terramancer" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, "Evolving Wilds", Battlefield);
            t.phase(B, Step::Main1);
            t.act(a);
            assert_eq!(t.lib(A), 29);
            assert_eq!(t.count(&t.g.battlefield, W), 6);
        }
        "Deep Space 9" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.lib(A), 26);
            assert_eq!(t.g.battlefield.len(), 34);
        }
        "Deepglow Skate" => {
            let a = t.add(db, A, BAL, Battlefield);
            let b = t.add(db, A, "Battlegrowth", Hand);
            t.spell(b, O(a));
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(a, 2);
        }
        "Aradesh, the Founder" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Battlefield);
            let d = t.add(db, A, G, Hand);
            t.spell(d, O(c));
            t.attack(c);
            t.has(c, "DoubleStrike");
            t.pt(c, 8, 7);
            t.hands(1, 0);
            t.tap(a, true);
        }
        "Deepway Navigator" => {
            let a = t.add(db, A, "Merfolk of the Pearl Trident", Battlefield);
            t.hit(a);
            t.tap(a, true);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.tap(a, false);
        }
        "Demonic Junker" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, B, BAL, Battlefield);
            t.all = true;
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(A, BEAR);
            t.dead(B, BAL);
            t.ctr(c, 2);
        }
        "Demonic Pact" => {
            let c = t.add(db, A, n, Battlefield);
            t.count = Some(0);
            t.up();
            t.life(44, 36);
        }
        "Depth Defiler" => {
            let a = t.add(db, B, V, Battlefield);
            t.aim = O(a);
            t.count = Some(0);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.held(B, V);
        }
        "Descendant of Storms" => {
            let c = t.add(db, A, n, Battlefield);
            t.attack(c);
            t.ctr(c, 1);
            t.pt(c, 3, 2);
        }
        "Desert Warfare" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Rummaging Goblin", Battlefield);
            let b = t.add(db, A, "Desert", Hand);
            t.act(a);
            t.dead(A, "Desert");
            t.end();
            t.still(t.find(A, "Desert"));
            let a = t.add(db, A, "Desert", Battlefield);
            let b = t.add(db, A, "Desert", Battlefield);
            let d = t.add(db, A, "Desert", Battlefield);
            let e = t.add(db, A, "Desert", Battlefield);
            t.next();
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            let z = t.tokens("Warrior", 5);
            for x in z {
                t.has(x, "Haste")
            }
        }
        "Desolation" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.find(A, W);
            t.mana(a);
            t.prefer = W;
            t.end();
            t.dead(A, W);
            t.life(38, 40);
        }
        "Desperate Futurescribe" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.pt(a, 3, 3);
        }
        "Diluvian Primordial" => {
            let a = t.add(db, B, "Divination", Graveyard);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.hands(2, 0);
            t.check(t.last(a), Exile);
        }
        "Dimir Spybug" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Barrier of Bones", Hand);
            t.cast(a);
            t.ctr(c, 1);
        }
        "Aragorn, Hornburg Hero" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            t.attack(a);
            t.has(a, "FirstStrike");
            t.phase(A, Step::Main2);
            t.ctr(a, 1);
            t.next();
            t.hit(a);
            t.ctr(a, 2);
        }
        "Disa the Restless" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            t.hit(a);
            assert_eq!(t.all_tokens(A).len(), 1);
        }
        "Disinformation Campaign" => {
            let a = t.add(db, B, V, Hand);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.hands(1, 0);
            t.dead(B, V);
            let a = t.add(db, A, "Barrier of Bones", Hand);
            t.cast(a);
            t.held(A, n);
        }
        "Distracted Botanist" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Graveyard);
            let d = t.add(db, A, SH, Hand);
            t.spell(d, O(c));
            t.dead(A, n);
            let b = t.add(db, A, "Zombify", Hand);
            t.spell(b, O(a));
            t.still(t.find(A, MEM));
            t.hands(1, 0);
            t.life(41, 40);
        }
        "Diver Skaab" => {
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, B, BEAR, Battlefield);
            t.aim = O(b);
            t.prefer = V;
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(A, V);
            t.check(t.last(b), Library);
        }
        "Djeru and Hazoret" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Isamaru, Hound of Konda", Library);
            t.attack(c);
            t.check(t.last(a), Exile);
            t.tap(c, false);
        }
        "Doctor Doom, King of Latveria" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Rummaging Goblin", Battlefield);
            let b = t.add(db, A, W, Hand);
            t.act(a);
            t.life(40, 38);
        }
        "Don Andres, the Renegade" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, "Divination", Library);
            let d = t.add(db, A, "Gríma, Saruman's Footman", Battlefield);
            t.hit(d);
            t.hands(2, 0);
            t.tokens("Treasure", 2);
        }
        "Doomed Artisan" => {
            let c = t.add(db, A, n, Battlefield);
            t.end();
            t.token("Sculpture", 1, 1);
        }
        "Dr. Beverly Crusher" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Revitalize", Hand);
            t.cast(a);
            t.ctr(c, 2);
        }
        "Dragonhawk, Fate's Tempest" => {
            let a = t.add(db, A, BAL, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.amount(A, Exile), 2);
            t.end();
            t.life(40, 36);
            t.next();
            t.attack(c);
            assert_eq!(t.amount(A, Exile), 4);
            t.phase(A, Step::Main2);
            t.life(40, 31);
            t.end();
            t.life(40, 27);
        }
        "Arbiter of Knollridge" => {
            let a = t.add(db, A, SH, Hand);
            t.spell(a, P(B));
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.life(40, 40);
        }
        "Drizzt Do'Urden" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let z = t.token("Cat", 4, 1);
            t.has(z, "Trample");
            let a = t.add(db, A, SH, Hand);
            t.spell(a, O(z));
            t.ctr(c, 1);
        }
        "Dwarven Mine" => {
            let c = t.add(db, A, n, Hand);
            t.land(c);
            t.token("Dwarf", 1, 1);
        }
        "Dyadrine, Synthesis Amalgam" => {
            let a = t.add(db, A, "Arcbound Worker", Hand);
            t.cast(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.next();
            let a = t.find(A, "Arcbound Worker");
            let z = t.va(c);
            t.count = Some(1);
            t.attack(a);
            t.ctr(c, z - 1);
            t.hands(2, 1);
            t.token("Robot", 2, 2);
        }
        "Earth Village Ruffians" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.find(A, I);
            t.aim = O(a);
            let b = t.add(db, A, SH, Hand);
            t.spell(b, O(c));
            t.pt(a, 2, 2);
        }
        "Earthbending Student" => {
            let a = t.find(A, W);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.pt(a, 2, 2);
            t.has(a, "Vigilance");
        }
        "Earthbind" => {
            let a = t.add(db, A, "Serra Angel", Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            assert!(!t.kw(a, "Flying"));
        }
        "Eater of Virtue" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, DRAKE, Battlefield);
            t.equip(c, a);
            let b = t.add(db, A, SH, Hand);
            t.spell(b, O(a));
            t.check(t.last(a), Exile);
            let d = t.add(db, A, BEAR, Battlefield);
            t.equip(c, d);
            t.has(d, "Flying");
        }
        "Ebonblade Reaper" => {
            let c = t.add(db, A, n, Battlefield);
            t.attack(c);
            t.life(20, 40);
            t.phase(A, Step::Main2);
            t.life(20, 19);
        }
        "Edgar Markov" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Vampire Lacerator", Hand);
            t.cast(a);
            let z = t.token("Vampire", 1, 1);
            t.attack(c);
            t.pt(z, 2, 2);
            t.ctr(c, 1);
        }
        "Eivor, Wolf-Kissed" => {
            let c = t.add(db, A, n, Battlefield);
            t.hit(c);
            assert_eq!(t.lib(A), 23);
            assert_eq!(t.amount(A, Graveyard), 6);
        }
        "Arcades, the Strategist" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Wall of Wood", Hand);
            t.cast(a);
            t.hands(1, 0);
            t.next();
            let a = t.find(A, "Wall of Wood");
            t.hit(a);
            t.life(40, 37);
        }
        "Elder Cathar" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Battlefield);
            t.aim = O(a);
            let b = t.add(db, A, "Murder", Hand);
            t.spell(b, O(c));
            t.pt(a, 4, 3);
        }
        "Elder Land Wurm" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, V, Battlefield);
            t.enemy(a);
            t.block(c, a);
            assert!(!t.kw(c, "Defender"));
        }
        "Eldrazi Obligator" => {
            let a = t.add(db, B, BAL, Battlefield);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.g.obj(a).controller, A);
            t.has(a, "Haste");
            t.phase(B, Step::Main1);
            assert_eq!(t.g.obj(a).controller, B);
        }
        "Electro, Assaulting Battery" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, P(B));
            assert_eq!(t.g.player(A).pool.total(), 1);
            t.phase(A, Step::Main2);
            assert_eq!(t.g.player(A).pool.total(), 1);
        }
        "Elfhame Sanctuary" => {
            let c = t.add(db, A, n, Battlefield);
            t.prefer = S;
            t.up();
            t.held(A, S);
            t.phase(A, Step::Main1);
            t.hands(1, 1);
        }
        "Elim Garak, Simple Tailor" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Abuna's Chant", Hand);
            t.free(a);
            t.life(47, 38);
        }
        "Ellivere of the Wild Court" => {
            let a = t.add(db, A, V, Battlefield);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.g.obj(t.tokens("Role", 1)[0]).attached_to, Some(a));
            t.hit(a);
            t.hands(1, 0);
        }
        "Embereth Skyblazer" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Battlefield);
            t.attack(c);
            t.pt(c, 5, 3);
            t.pt(a, 2, 1);
            t.has(c, "Flying");
            t.phase(B, Step::Main1);
            t.pt(c, 4, 3);
        }
        "Emberwilde Captain" => {
            let a = t.add(db, B, BEAR, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.enemy(a);
            t.life(40, 39);
        }
        "Emergent Woodwurm" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Library);
            t.prefer = BEAR;
            t.attack(c);
            t.pt(t.find(A, BEAR), 2, 2);
        }
        "Arcbound Fiend" => {
            let a = t.add(db, A, "Arcbound Worker", Hand);
            t.cast(a);
            let a = t.find(A, "Arcbound Worker");
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.aim = O(a);
            t.up();
            t.ctr(c, 4);
            t.dead(A, "Arcbound Worker");
        }
        "Emrakul, the World Anew" => {
            let a = t.add(db, B, BAL, Battlefield);
            let b = t.add(db, B, DRAKE, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.g.obj(a).controller, A);
            assert_eq!(t.g.obj(b).controller, A);
        }
        "Enchanter's Bane" => {
            let c = t.add(db, A, n, Battlefield);
            t.count = Some(1);
            t.aim = O(c);
            t.end();
            t.life(38, 40);
        }
        "Endangered Armodon" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Hand);
            t.cast(a);
            t.dead(A, n);
        }
        "Endurance" => {
            let a = t.add(db, B, V, Graveyard);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.amount(B, Graveyard), 0);
            assert_eq!(t.lib(B), 31);
        }
        "Energy Chamber" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Battlefield);
            t.count = Some(0);
            t.up();
            t.pt(a, 2, 2);
        }
        "Entropic Specter" => {
            let a = t.add(db, B, V, Hand);
            let b = t.add(db, B, BEAR, Hand);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.pt(c, 2, 2);
            t.next();
            t.hit(c);
            t.hands(1, 2);
            t.pt(c, 2, 2);
        }
        "Ephara, God of the Polis" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Hand);
            t.cast(a);
            t.phase(B, Step::Upkeep);
            t.hands(1, 0);
        }
        "Epic Struggle" => {
            let c = t.add(db, A, n, Battlefield);
            for _ in 0..20 {
                t.add(db, A, MEM, Battlefield);
            }
            t.until(|g| matches!(g.pending(), Decision::GameOver { .. }));
            assert!(matches!(t.g.pending(),Decision::GameOver{winners} if winners==vec![A]));
        }
        "Evolving Adaptive" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(c, 1);
            let a = t.add(db, A, BAL, Hand);
            t.cast(a);
            t.ctr(c, 2);
        }
        "Expedited Inheritance" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Battlefield);
            let b = t.add(db, A, MEM, Library);
            let d = t.add(db, A, SH, Hand);
            t.spell(d, O(a));
            assert_eq!(t.amount(A, Exile), 2);
            assert!(t.can(t.last(b)));
        }
        "Agrus Kos, Wojek Veteran" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, A, "Raging Goblin", Battlefield);
            t.group(&[a, b, c]);
            t.pt(c, 5, 5);
            t.pt(a, 2, 3);
            t.pt(b, 3, 1);
            t.phase(B, Step::Main1);
            t.pt(c, 3, 3);
        }
        "Archfiend of Spite" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BEAR, Battlefield);
            t.yes = false;
            t.enemy(a);
            t.block(c, a);
            t.phase(B, Step::Main2);
            t.life(40, 38);
        }
        "Experimental Confectioner" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let z = t.tokens("Food", 1)[0];
            t.act(z);
            t.token("Rat", 1, 1);
        }
        "Exploratory Mission" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Library);
            let b = t.add(db, A, I, Hand);
            t.land(b);
            t.ctr(c, 1);
            t.check(t.last(a), Exile);
            assert!(t.can(t.last(a)));
        }
        "Exuberant Fuseling" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(c, 1);
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, A, SH, Hand);
            t.spell(b, O(a));
            t.ctr(c, 2);
        }
        "Eyes of the Watcher" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, SH, Hand);
            t.submit(Action::cast(a, vec![P(B)]));
            t.until(|g| g.pending().purpose() == Some(Purpose::Scry));
            assert_eq!(t.spell_mana(), 2);
        }
        "Fable of Wolf and Owl" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Hand);
            t.cast(a);
            let b = t.add(db, A, DRAKE, Hand);
            t.cast(b);
            t.token("Wolf", 2, 2);
            let z = t.token("Bird", 1, 1);
            t.has(z, "Flying");
        }
        "Faces of the Past" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, BEAR, Battlefield);
            t.count = Some(0);
            let d = t.add(db, A, SH, Hand);
            t.spell(d, O(a));
            t.tap(b, true);
        }
        "Fall from Favor" => {
            let a = t.add(db, B, BEAR, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            t.tap(a, true);
            t.phase(B, Step::Main1);
            t.tap(a, true);
            t.hands(1, 1);
        }
        "Family's Favor" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Battlefield);
            t.aim = O(a);
            t.attack(a);
            t.ctr(a, 1);
            t.phase(A, Step::Main2);
            t.ctr(a, 0);
            t.hands(1, 0);
        }
        "Fear of Missing Out" => {
            let a = t.add(db, A, V, Hand);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(A, V);
            t.hands(1, 0);
            t.next();
            let a = t.add(db, A, F, Graveyard);
            let b = t.add(db, A, AX, Graveyard);
            let d = t.add(db, A, SH, Graveyard);
            t.aim = O(c);
            t.attack(c);
            t.tap(c, false);
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.submit(Action::DeclareAttackers {
                attackers: vec![(c, P(B))],
            });
            t.until(ready);
            t.tap(c, true);
        }
        "Archfiend of the Dross" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(c, 4);
            t.up();
            t.ctr(c, 3);
            let a = t.add(db, B, V, Battlefield);
            let d = t.add(db, A, SH, Hand);
            t.spell(d, O(a));
            t.life(40, 38);
        }
        "Fear of Ridicule" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BEAR, Library);
            t.hit(c);
            t.token("Bear", 1, 1);
            t.check(t.last(a), Exile);
        }
        "Fearless Swashbuckler" => {
            let a = t.add(db, A, "Smuggler's Copter", Battlefield);
            let b = t.add(db, A, BEAR, Battlefield);
            t.prefer = BEAR;
            t.count = Some(1);
            t.act(a);
            let c = t.add(db, A, n, Battlefield);
            t.group(&[c, a]);
            t.hands(1, 0);
            assert_eq!(t.lib(A), 26);
        }
        "Feather, the Redeemed" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, G, Hand);
            t.spell(a, O(c));
            t.check(t.last(a), Exile);
            t.end();
            t.held(A, G);
        }
        "Feed the Pack" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            t.end();
            t.dead(A, BEAR);
            t.tokens("Wolf", 2);
        }
        "Fell Stinger" => {
            let a = t.add(db, A, V, Battlefield);
            t.prefer = V;
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(A, V);
            t.life(40, 38);
            t.hands(0, 2);
        }
        "Feywild Trickster" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Arcane Investigator", Battlefield);
            t.act(a);
            let z = t.token("Dragon", 1, 1);
            t.has(z, "Flying");
        }
        "Fight Rigging" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let a = t.add(db, A, BEAR, Battlefield);
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.pt(a, 3, 3);
        }
        "Filigree Racer" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 4);
            t.next();
            let a = t.add(db, A, V, Battlefield);
            t.act(c);
            let a = t.add(db, A, SH, Graveyard);
            t.aim = O(a);
            t.attack(c);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 2);
            t.phase(A, Step::Main2);
            assert!(t.can(a));
            let j = t
                .legal(a)
                .into_iter()
                .find(|x| matches!(x, Action::Cast { .. }))
                .unwrap();
            t.run(j);
            t.check(t.last(a), Exile);
        }
        "Fireflux Squad" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Battlefield);
            let b = t.add(db, A, BAL, Library);
            t.aim = O(a);
            t.group(&[c, a]);
            t.check(t.last(a), Exile);
            t.tap(t.find(A, BAL), true);
            t.phase(A, Step::Main2);
            t.life(40, 32);
        }
        "Flameshadow Conjuring" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Hand);
            t.cast(a);
            let z = t.token("Soldier", 2, 1);
            t.has(z, "Haste");
            t.end();
            t.tokens("Soldier", 0);
        }
        "Archive Arbiter" => {
            t.count = Some(1);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.life(44, 40);
        }
        "Flamespeaker Adept" => {
            let c = t.add(db, A, n, Battlefield);
            let v = t.pow(c);
            let a = t.add(db, A, "Preordain", Hand);
            t.cast(a);
            assert_eq!(t.pow(c), v + 2);
            t.has(c, "FirstStrike");
        }
        "Foe-Razer Regent" => {
            let a = t.add(db, B, V, Battlefield);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(B, V);
            t.end();
            t.ctr(c, 2);
        }
        "Foreboding Steamboat" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, V, Battlefield);
            let d = t.add(db, B, BAL, Battlefield);
            let e = t.add(db, B, MEM, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            for x in [a, b, d, e] {
                t.check(t.last(x), Exile)
            }
            t.next();
            let f = t.add(db, A, BAL, Battlefield);
            t.act(c);
            t.attack(c);
            t.tokens("Clue", 1);
            let mut z = vec![];
            for x in [a, b, d, e] {
                let x = t.last(x);
                if t.g.obj(x).zone == Exile {
                    z.push(x)
                } else {
                    t.check(x, Graveyard)
                }
            }
            assert_eq!(z.len(), 3);
            t.phase(A, Step::Main2);
            let f = t.add(db, A, "Disenchant", Hand);
            t.spell(f, O(c));
            for x in z {
                t.still(t.last(x))
            }
        }
        "Form of the Squirrel" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let z = t.token("Squirrel", 1, 1);
            let a = t.add(db, B, SH, Hand);
            t.phase(B, Step::Main1);
            t.submit(Action::cast(a, vec![O(z)]));
            t.until(|g| matches!(g.pending(), Decision::GameOver { .. }));
            assert!(matches!(t.g.pending(),Decision::GameOver{winners} if winners==vec![B]));
        }
        "Forsaken Miner" => {
            let c = t.add(db, A, n, Graveyard);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, P(B));
            t.still(t.find(A, n));
        }
        "Forsaken Monument" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.find(A, "Wastes");
            let v =
                t.g.legal_mana_actions(A, &|x| x == a)
                    .into_iter()
                    .next()
                    .unwrap();
            t.run(v);
            assert_eq!(t.g.player(A).pool.total(), 2);
            let a = t.add(db, A, MEM, Hand);
            t.cast(a);
            t.life(42, 40);
        }
        "Forsaken Wastes" => {
            let c = t.add(db, A, n, Battlefield);
            t.phase(B, Step::Upkeep);
            t.life(40, 39);
        }
        "Free-for-All" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, B, BAL, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.check(t.last(a), Exile);
            t.check(t.last(b), Exile);
            t.phase(B, Step::Upkeep);
            assert_eq!(t.armed(B), 1);
        }
        "Freelance Muscle" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Battlefield);
            t.attack(c);
            t.pt(c, 8, 8);
            t.phase(B, Step::Main1);
            t.pt(c, 4, 4);
        }
        "Friendly Neighborhood" => {
            let a = t.find(A, F);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            t.tokens("Citizen", 3);
        }
        "Archivist of Gondor" => {
            let c = t.add(db, A, n, Battlefield);
            let z =
                t.g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
            t.cast(z);
            t.next();
            let a = t.find(A, "Isamaru, Hound of Konda");
            t.hit(a);
            t.end();
            t.hands(3, 1);
        }
        "Frost Fair Lure Fish" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            for z in t.tokens("Treasure", 2) {
                t.tap(z, true)
            }
            for z in t.tokens("Fish", 2) {
                t.has(z, "Haste")
            }
        }
        "Fumulus, the Infestation" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Mogg Fanatic", Battlefield);
            t.act(a);
            let z = t.token("Insect", 1, 1);
            t.has(z, "Flying");
            t.next();
            t.attack(z);
            t.life(40, 39);
        }
        "G'raha Tia, Scion Reborn" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Divination", Hand);
            t.cast(a);
            t.life(37, 40);
            t.token("Hero", 4, 4);
            let b = t.add(db, A, AX, Hand);
            t.cast(b);
            t.life(37, 40);
        }
        "Gabriel Lorca, Mirror Menace" => {
            let c = t.add(db, A, n, Graveyard);
            let a = t.add(db, A, "Abuna's Chant", Hand);
            t.free(a);
            t.held(A, n);
        }
        "Galactus, Devourer of Worlds" => {
            let a = t.add(db, B, V, Battlefield);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.check(t.last(a), Exile);
        }
        "Gamekeeper" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Library);
            let x = t.add(db, A, "Doom Blade", Hand);
            t.spell(x, O(c));
            t.check(t.last(c), Exile);
            t.still(t.find(A, BAL));
        }
        "Gandalf, Friend of the Shire" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Battlefield);
            t.prefer = V;
            let a = t.add(db, A, "Birthday Escape", Hand);
            t.cast(a);
            t.hands(2, 0);
        }
        "Garna, Bloodfist of Keld" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, A, SH, Hand);
            t.spell(b, O(a));
            t.life(40, 39);
        }
        "Gauntlet of Power" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let a = t.find(A, R);
            let v =
                t.g.legal_mana_actions(A, &|x| x == a)
                    .into_iter()
                    .next()
                    .unwrap();
            t.run(v);
            assert_eq!(t.g.player(A).pool.total(), 2);
        }
        "Gearbane Orangutan" => {
            let a = t.add(db, B, AX, Battlefield);
            t.count = Some(0);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(B, AX);
            t.next();
            let a = t.add(db, A, AX, Battlefield);
            t.count = Some(1);
            let b = t.add(db, A, n, Hand);
            t.cast(b);
            let o = t.last(b);
            t.ctr(o, 2);
            t.dead(A, AX);
        }
        "Archivist of Oghma" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, "Evolving Wilds", Battlefield);
            t.phase(B, Step::Main1);
            t.act(a);
            t.life(41, 40);
            t.hands(1, 1);
        }
        "Gearshift Ace" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Smuggler's Copter", Battlefield);
            t.act(a);
            t.has(a, "FirstStrike");
            t.tap(c, true);
        }
        "Giant's Amulet" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let a = t.g.obj(c).attached_to.unwrap();
            assert!(t.kind(a, "Giant") && t.kind(a, "Wizard"));
            assert!(t.g.obj(a).token);
            let b = t.add(db, A, BEAR, Battlefield);
            t.equip(c, b);
            t.pt(b, 2, 3);
        }
        "Gigantiform" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            t.pt(a, 8, 8);
            t.has(a, "Trample");
        }
        "Gimli's Reckless Might" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Battlefield);
            let b = t.add(db, A, BAL, Battlefield);
            let b = t.add(db, B, V, Battlefield);
            t.aim = O(a);
            t.attack(a);
            t.dead(B, V);
        }
        "Gimli, Mournful Avenger" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, A, MEM, Battlefield);
            let d = t.add(db, A, SH, Hand);
            t.spell(d, O(a));
            t.ctr(c, 1);
            let e = t.add(db, A, SH, Hand);
            t.spell(e, O(b));
            t.ctr(c, 2);
            t.has(c, "Indestructible");
        }
        "Gitrog, Horror of Zhava" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, V, Battlefield);
            t.phase(A, Step::Main2);
            t.tap(c, true);
            t.dead(B, V);
            assert_eq!(t.lib(A), 29);
        }
        "Glaciers" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.find(A, R);
            assert!(t.kind(a, "Plains"));
            t.yes = false;
            t.up();
            t.dead(A, n);
            assert!(t.kind(a, "Mountain"));
        }
        "Glass Asp" => {
            let c = t.add(db, A, n, Battlefield);
            t.yes = false;
            t.hit(c);
            t.life(40, 38);
            t.phase(B, Step::Main1);
            t.life(40, 36);
        }
        "Glorious Enforcer" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, P(B));
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.has(c, "DoubleStrike");
        }
        "Glorious Sunrise" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            t.count = Some(0);
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.pt(a, 3, 3);
            t.has(a, "Trample");
        }
        "Ardbert, Warrior of Darkness" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Hand);
            t.cast(a);
            t.has(c, "Vigilance");
            t.ctr(c, 1);
            let b = t.add(db, A, ZOMBIE, Hand);
            t.cast(b);
            t.has(c, "Menace");
            t.ctr(c, 2);
        }
        "Goblin Assassin" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            assert_eq!(
                t.events
                    .iter()
                    .filter(|v| matches!(v, Event::CoinFlipped { .. }))
                    .count(),
                2
            );
        }
        "Goblin Crash Pilot" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Smuggler's Copter", Battlefield);
            t.act(a);
            t.has(a, "Haste");
            t.tap(c, true);
            t.end();
            t.dead(A, "Smuggler's Copter");
            t.life(40, 37);
        }
        "Goblin Influx Array" => {
            let c = t.add(db, A, n, Battlefield);
            t.end();
            t.hands(1, 0);
        }
        "Goblin Maskmaker" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Willbender", Hand);
            t.attack(c);
            t.phase(A, Step::Main2);
            let z = t.spell_mana();
            let b = t.mask(a);
            assert_eq!(t.spell_mana(), z + 2);
        }
        "Goblin Trapfinder" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Library);
            let b = t.add(db, A, SH, Hand);
            t.spell(b, O(c));
            t.held(A, V);
            t.cast(t.last(a));
            let a = t.find(A, V);
            t.has(a, "Haste");
        }
        "Goblin Traprunner" => {
            let c = t.add(db, A, n, Battlefield);
            t.attack(c);
            let z = t
                .events
                .iter()
                .filter(|x| matches!(x, Event::CoinFlipped { won: true, .. }))
                .count();
            assert_eq!(
                t.events
                    .iter()
                    .filter(|x| matches!(x, Event::CoinFlipped { .. }))
                    .count(),
                3
            );
            for x in t.tokens("Goblin", z) {
                t.tap(x, true)
            }
        }
        "Goblins of the Flarg" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Dwarven Miner", Hand);
            t.cast(a);
            t.dead(A, n);
        }
        "God-Eternal Kefnet" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Divination", Library);
            t.next();
            t.hands(3, 1);
            t.held(A, "Divination");
        }
        "Goliath Daydreamer" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, P(B));
            t.check(t.last(a), Exile);
            assert_eq!(t.va(t.last(a)), 1);
            t.attack(c);
            t.life(40, 36);
        }
        "Graceful Antelope" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.find(B, I);
            t.aim = O(a);
            t.hit(c);
            assert!(t.kind(a, "Plains"));
            let x = t.add(db, A, "Doom Blade", Hand);
            t.spell(x, O(c));
            assert!(t.kind(a, "Island"));
        }
        "Ardent Dustspeaker" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, SH, Graveyard);
            t.attack(c);
            t.check(t.last(a), Library);
            assert_eq!(t.amount(A, Exile), 2);
            t.phase(A, Step::Main2);
            assert!(t.g.player(A).exile.iter().any(|&x| t.can(x)));
        }
        "Graf Reaver" => {
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, B, "Jace Beleren", Battlefield);
            t.prefer = V;
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(A, V);
            t.dead(B, "Jace Beleren");
            t.up();
            t.life(39, 40);
        }
        "Grave Sifter" => {
            let a = t.add(db, A, BEAR, Graveyard);
            t.prefer = "Bear";
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.held(A, BEAR);
        }
        "Greasefang, Okiba Boss" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Smuggler's Copter", Graveyard);
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            let a = t.find(A, "Smuggler's Copter");
            t.has(a, "Haste");
            t.end();
            t.held(A, "Smuggler's Copter");
        }
        "Greensleeves, Maro-Sorcerer" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, W, Hand);
            t.land(a);
            t.token("Badger", 3, 3);
        }
        "Grey Knight Paragon" => {
            let a = t.add(db, B, V, Battlefield);
            let c = t.add(db, A, n, Hand);
            t.enemy(a);
            t.until(|g| g.pending().player() == Some(A));
            t.cast(c);
            t.dead(B, V);
        }
        "Grip of Chaos" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, BAL, Battlefield);
            let d = t.add(db, A, G, Hand);
            t.spell(d, O(a));
            assert_eq!(t.pow(a) + t.pow(b), 9);
        }
        "Grolnok, the Omnivore" => {
            let c = t.add(db, A, n, Battlefield);
            t.attack(c);
            assert_eq!(t.amount(A, Exile), 3);
            assert!(t.g.player(A).exile.iter().all(|&x| t.va(x) == 1));
        }
        "Grudge Keeper" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Messenger Jays", Hand);
            t.submit(Action::cast(a, vec![]));
            t.until(|g| g.pending().purpose() == Some(Purpose::Vote));
            t.submit(Action::PickOptions { picks: vec![0] });
            t.until(|g| g.pending().purpose() == Some(Purpose::Vote));
            t.run(Action::PickOptions { picks: vec![1] });
            t.life(40, 38);
        }
        "Guiding Hydra" => {
            let c = t.add(db, A, n, Hand);
            t.cast_x(c, 2);
            let a = t.find(A, n);
            let b = t.add(db, A, V, Battlefield);
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.ctr(a, 1);
            t.pt(b, 3, 2);
        }
        "Argentum Masticore" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Hand);
            let a = t.add(db, B, V, Battlefield);
            t.aim = O(a);
            t.up();
            t.dead(A, BAL);
            t.dead(B, V);
            t.still(c);
        }
        "Gunner Conscript" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Holy Strength", Hand);
            t.spell(a, O(c));
            let b = t.add(db, A, "Murder", Hand);
            t.spell(b, O(c));
            t.tokens("Junk", 1);
        }
        "Gurmag Drowner" => {
            let a = t.add(db, A, V, Battlefield);
            t.prefer = V;
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(A, V);
            t.hands(1, 0);
            assert_eq!(t.amount(A, Graveyard), 4);
        }
        "Gwenom, Remorseless" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, I, Library);
            t.attack(c);
            t.phase(A, Step::Main2);
            assert!(t.can(a));
            t.land(a);
            t.still(t.find(A, I));
        }
        "HYDRA Troopers" => {
            let a = t.add(db, A, V, Graveyard);
            let b = t.add(db, A, BEAR, Graveyard);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let z = t.token("Villain", 2, 1);
            t.tap(z, true);
            t.has(z, "Menace");
        }
        "Haakon, Stromgald Scourge" => {
            let c = t.add(db, A, n, Graveyard);
            t.free(c);
            let c = t.find(A, n);
            let a = t.add(db, A, "White Knight", Graveyard);
            assert!(t.can(a));
            let b = t.add(db, A, "Murder", Hand);
            t.spell(b, O(c));
            t.life(38, 40);
        }
        "Halfdane" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            t.aim = O(a);
            t.up();
            t.pt(c, 2, 2);
        }
        "Hangar Scrounger" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Hand);
            t.attack(c);
            t.dead(A, V);
            t.hands(1, 0);
        }
        "Hapatra, Vizier of Poisons" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Battlefield);
            t.aim = O(a);
            t.hit(c);
            t.pt(a, 3, 3);
            let s = t.token("Snake", 1, 1);
            t.has(s, "Deathtouch");
        }
        "Harbinger of the Tides" => {
            let a = t.add(db, B, BEAR, Battlefield);
            let c = t.add(db, A, n, Hand);
            t.enemy(a);
            t.phase(A, Step::Main1);
            t.cast(c);
            t.held(B, BEAR);
        }
        "Harmonious Archon" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            for z in t.tokens("Human", 2) {
                t.pt(z, 3, 3)
            }
        }
        "Arm-Mounted Anchor" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            t.equip(c, a);
            t.pt(a, 4, 4);
            t.has(a, "Menace");
            t.hit(a);
            assert_eq!(t.lib(A), 28);
            assert_eq!(t.amount(A, Graveyard), 2);
        }
        "Harvesttide Sentry" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Battlefield);
            let d = t.add(db, A, BAL, Battlefield);
            let b = t.add(db, B, BEAR, Battlefield);
            t.attack(c);
            assert!(!t.blocks(c, b));
        }
        "Haytham Kenway" => {
            let a = t.add(db, B, V, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.check(t.last(a), Exile);
            let x = t.add(db, A, "Doom Blade", Hand);
            t.spell(x, O(c));
            t.still(t.last(a));
        }
        "Hei Bai, Spirit of Balance" => {
            let a = t.add(db, A, V, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(A, V);
            t.ctr(c, 2);
            t.next();
            let a = t.add(db, A, V, Battlefield);
            t.attack(c);
            t.ctr(c, 4);
        }
        "Herald of Amity" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, "Holy Strength", Library);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.pt(a, 3, 4);
            assert_eq!(t.amount(A, Exile), 0);
            assert_eq!(t.lib(A), 30);
            t.next();
            let p = t.pow(c);
            t.attack(c);
            assert_eq!(t.pow(c), p + 1);
            t.phase(B, Step::Main1);
            assert_eq!(t.pow(c), p);
        }
        "Herald's Horn" => {
            t.prefer = "Bear";
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let a = t.add(db, A, BEAR, Library);
            t.up();
            t.held(A, BEAR);
        }
        "Herigast, Erupting Nullkite" => {
            let a = t.add(db, A, V, Hand);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.check(t.last(a), Exile);
            t.hands(3, 0);
        }
        "Hibernation's End" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Library);
            t.up();
            t.ctr(c, 1);
            t.still(t.find(A, V));
        }
        "Hidetsugu and Kairi" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.hands(1, 0);
            assert_eq!(t.lib(A), 29);
        }
        "Hive Mind" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Divination", Hand);
            t.cast(a);
            t.hands(2, 2);
        }
        "Holy Avenger" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Battlefield);
            let b = t.add(db, A, "Holy Strength", Hand);
            t.equip(c, a);
            t.has(a, "DoubleStrike");
            t.hit(a);
            t.pt(a, 5, 6);
        }
        "Armix, Filigree Thrasher" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, AX, Battlefield);
            let b = t.add(db, A, MEM, Hand);
            let a = t.add(db, B, BAL, Battlefield);
            t.aim = O(a);
            t.attack(c);
            t.pt(a, 1, 1);
            t.dead(A, MEM);
            t.phase(B, Step::Main1);
            t.pt(a, 4, 4);
        }
        "Homer, the Hermit" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, I, Hand);
            t.land(a);
            assert_eq!(t.lib(B), 28);
        }
        "Hostility" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, P(B));
            t.life(40, 40);
            t.tokens("Elemental", 2);
        }
        "Hound of Urabrask" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, "Doom Blade", Hand);
            t.spell(x, O(c));
            let z = t.last(c);
            t.pt(z, 4, 4);
            t.has(z, "DoubleStrike");
        }
        "Hunted Nightmare" => {
            let a = t.add(db, B, V, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.has(a, "Deathtouch");
        }
        "Hydro-Man, Fluid Felon" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, DRAKE, Hand);
            t.cast(a);
            t.pt(c, 3, 3);
            t.attack(c);
            t.end();
            t.tap(c, false);
            assert!(!t.g.is_creature(c));
            t.mana(c);
        }
        "Hydroid Krasis" => {
            let c = t.add(db, A, n, Hand);
            t.cast_x(c, 5);
            t.hands(2, 0);
            t.life(42, 40);
            let a = t.find(A, n);
            t.ctr(a, 5);
        }
        "Hydroponics Architect" => {
            let c = t.add(db, A, n, Battlefield);
            t.attack(c);
            assert_eq!(
                t.g.player(A)
                    .library
                    .iter()
                    .filter(|&&x| t.kind(x, "Island"))
                    .count(),
                7
            );
        }
        "Ian Malcolm, Chaotician" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Divination", Hand);
            t.cast(a);
            t.hands(2, 0);
            assert_eq!(t.amount(A, Exile), 1);
        }
        "Ich-Tekik, Salvage Splicer" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let z = t.token("Golem", 3, 3);
            let a = t.add(db, A, MEM, Battlefield);
            let b = t.add(db, A, SH, Hand);
            t.spell(b, O(a));
            t.ctr(z, 1);
            t.ctr(c, 1);
        }
        "Ichor Synthesizer" => {
            let c = t.add(db, A, n, Battlefield);
            for i in 1..=4 {
                let x = t.add(db, A, AX, Hand);
                t.cast(x);
                t.ctr(c, i)
            }
            let a = t.add(db, B, BAL, Battlefield);
            t.attack(c);
            assert!(!t.blocks(c, a));
        }
        "Akki Battle Squad" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, AX, Hand);
            t.cast(b);
            let b = t.find(A, AX);
            t.equip(b, a);
            t.attack(a);
            t.tap(a, false);
            t.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
            assert_eq!(t.g.active, A);
            assert_eq!(t.g.turn, 5);
        }
        "Arms Scavenger" => {
            let c = t.add(db, A, n, Battlefield);
            t.up();
            assert_eq!(t.amount(A, Exile), 1);
        }
        "Ichorplate Golem" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Evolving Adaptive", Hand);
            t.cast(a);
            let a = t.find(A, "Evolving Adaptive");
            t.ctr(a, 2);
            t.pt(a, 3, 3);
        }
        "Identity Thief" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Battlefield);
            t.aim = O(a);
            t.attack(c);
            t.check(t.last(a), Exile);
            t.pt(c, 4, 4);
            t.phase(B, Step::Main1);
            t.pt(c, 0, 3);
            t.still(t.find(A, BAL));
        }
        "Illicit Masquerade" => {
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, A, BEAR, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(a, 1);
            t.ctr(b, 1);
        }
        "Illusionary Presence" => {
            let c = t.add(db, A, n, Battlefield);
            t.up();
            t.ctr(c, 1);
            assert!(t
                .g
                .card_view(c)
                .keywords
                .iter()
                .any(|k| format!("{k:?}").to_lowercase().contains("walk")));
        }
        "Imaryll, Elfhame Elite" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Llanowar Elves", Battlefield);
            t.attack(c);
            t.pt(c, 4, 4);
            t.phase(B, Step::Main1);
            t.pt(c, 3, 3);
        }
        "Imminent Doom" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(c, 1);
            let a = t.add(db, A, V, Hand);
            t.cast(a);
            t.ctr(c, 2);
            t.life(40, 39);
        }
        "Imperial Mask" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let a = t.add(db, B, SH, Hand);
            t.phase(B, Step::Main1);
            assert!(!t.legal(a).iter().any(|v|matches!(v,Action::Cast{choices,..}if choices.targets.iter().flatten().any(|&x|x==P(A)))));
        }
        "Improvising Aerialist" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Library);
            t.hit(c);
            t.has(c, "Flying");
            t.next();
            t.cast(t.last(a));
            let a = t.find(A, BEAR);
            t.has(a, "Flying");
        }
        "In Search of Greatness" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Hand);
            t.up();
            t.still(t.find(A, V));
        }
        "Infernal Captor" => {
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, B, BAL, Battlefield);
            t.prefer = V;
            t.aim = O(b);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(A, V);
            assert_eq!(t.g.obj(b).controller, A);
            t.has(b, "Haste");
            t.phase(B, Step::Main1);
            assert_eq!(t.g.obj(b).controller, B);
        }
        "Arrogant Bloodlord" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, MEM, Battlefield);
            t.attack(c);
            t.block(a, c);
            t.phase(A, Step::Main2);
            t.dead(A, n);
        }
        "Infinite Coursework" => {
            let a = t.add(db, B, DRAKE, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            t.tap(a, true);
            assert!(!t.kw(a, "Flying"));
            t.phase(B, Step::Main1);
            t.tap(a, true);
        }
        "Infinity Formula" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.pt(a, 3, 4);
            t.attack(a);
            t.life(42, 40);
            t.phase(A, Step::Main2);
            let b = t.add(db, A, V, Battlefield);
            t.equip(c, b);
            t.pt(b, 3, 3);
            t.pt(a, 2, 2);
        }
        "Inquisitor Captain" => {
            for _ in 0..25 {
                t.add(db, A, V, Library);
            }
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.lib(A), 54);
            t.hands(0, 0);
            t.still(t.find(A, V));
        }
        "Intrepid Adversary" => {
            t.count = Some(1);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(c, 1);
        }
        "Invader Parasite" => {
            let a = t.find(B, I);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.check(t.last(a), Exile);
            let a = t.add(db, B, I, Hand);
            t.phase(B, Step::Main1);
            t.land(a);
            t.life(40, 38);
        }
        "Iron Monger, Sadistic Tycoon" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "A.I.M. Scientists", Hand);
            t.cast(a);
            let a = t.find(A, "A.I.M. Scientists");
            t.ctr(a, 1);
            t.ctr(c, 1);
        }
        "Ivy, Gleeful Spellthief" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, G, Hand);
            t.spell(b, O(a));
            t.pt(a, 5, 5);
            t.pt(c, 5, 4);
        }
        "Jagged Poppet" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Hand);
            let b = t.add(db, A, BEAR, Hand);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, O(c));
            t.hands(0, 0);
            let a = t.add(db, B, SH, Hand);
            let b = t.add(db, B, MEM, Hand);
            let d = t.add(db, B, V, Hand);
            t.hit(c);
            t.hands(0, 0);
        }
        "Jake Sisko, War Correspondent" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, W, Hand);
            t.land(a);
            t.life(41, 40);
        }
        "Jean-Luc Picard, Luminary" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Darksteel Ingot", Hand);
            t.cast(a);
            t.hands(1, 0);
        }
        "Artillery Enthusiast" => {
            let a = t.add(db, A, BEAR, Hand);
            let b = t.add(db, A, ZOMBIE, Library);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(A, BEAR);
            t.held(A, ZOMBIE);
        }
        "Jessie Zane, Fangbringer" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.lib(A), 31);
            assert_eq!(t.count(&t.g.player(A).library, "Ambush Viper"), 1);
        }
        "Jhoira, Weatherlight Corsair" => {
            let a = t.add(db, B, AX, Library);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.still(t.find(A, AX));
            t.life(39, 40);
            t.next();
            let a = t.add(db, B, AX, Library);
            t.attack(c);
            assert_eq!(t.count(&t.g.battlefield, AX), 2);
            t.life(38, 40);
        }
        "Jin Sakai, Ghost of Tsushima" => {
            let c = t.add(db, A, n, Battlefield);
            t.count = Some(0);
            t.attack(c);
            t.has(c, "DoubleStrike");
            t.phase(A, Step::Main2);
            t.hands(2, 0);
        }
        "Jolly Gerbils" => {
            let c = t.add(db, A, n, Battlefield);
            db.add_custom_card("Name:Gift Probe\nTypes:Creature Bear\nPT:1/1\nManaCost:1\nK:Gift\nSVar:GiftAbility:DB$ Draw | NumCards$ 1 | Defined$ Promised");
            let a = t.add(db, A, "Gift Probe", Hand);
            let v = t
                .legal(a)
                .into_iter()
                .find(|x| matches!(x,Action::Cast{choices,..}if choices.gift_to==Some(B)))
                .unwrap();
            t.run(v);
            t.hands(1, 1);
        }
        "Jon Irenicus, the Exile" => {
            let c = t.add(db, A, n, Battlefield);
            t.end();
            assert_eq!(t.lib(B), 25);
        }
        "Journey to the Lost City" => {
            let c = t.add(db, A, n, Battlefield);
            t.up();
            assert!(t.amount(A, Exile) >= 3);
            assert_eq!(t.lib(A), 26);
            t.token("Wolf", 2, 2);
        }
        "Jyoti, Moag Ancient" => {
            let x = t.g.add_commander(A, db.get(n).unwrap());
            t.cast(x);
            t.token("Dryad", 1, 1);
        }
        "Kadena, Slinking Sorcerer" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Willbender", Hand);
            let z = t.mask(a);
            assert_eq!(t.spell_mana(), 0);
            t.hands(1, 0);
        }
        "Kaervek, the Punisher" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, ZOMBIE, Graveyard);
            let d = t.add(db, A, SH, Hand);
            t.spell(d, P(B));
            t.check(t.last(a), Exile);
            t.still(t.find(A, ZOMBIE));
            t.life(38, 38);
        }
        "Kalemne, Disciple of Iroas" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Serra Angel", Hand);
            t.cast(a);
            t.pt(c, 4, 4);
        }
        "Ashad, the Lone Cyberman" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let a = t.add(db, A, "Mogg Fanatic", Battlefield);
            t.act(a);
            t.dead(A, "Mogg Fanatic");
            t.ctr(c, 1);
        }
        "Kami of Restless Shadows" => {
            let a = t.add(db, A, "Rummaging Goblin", Graveyard);
            t.count = Some(0);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.held(A, "Rummaging Goblin");
        }
        "Kangee, Sky Warden" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, DRAKE, Battlefield);
            let b = t.add(db, A, BEAR, Battlefield);
            t.group(&[a, b, c]);
            t.pt(c, 5, 3);
            t.pt(a, 4, 2);
            t.pt(b, 2, 2);
            t.phase(B, Step::Main1);
            t.pt(c, 3, 3);
        }
        "Kappa Tech-Wrecker" => {
            let a = t.add(db, B, AX, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(c, 1);
            t.next();
            t.aim = O(a);
            t.hit(c);
            t.ctr(c, 0);
            t.check(t.last(a), Exile);
        }
        "Karai, Future of the Foot" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Graveyard);
            t.hit(c);
            t.held(A, MEM);
        }
        "Karametra, God of Harvests" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Hand);
            t.cast(a);
            assert_eq!(t.lib(A), 29);
            t.tap(
                *t.g.battlefield[t.g.battlefield.len() - 2..]
                    .first()
                    .unwrap(),
                true,
            );
        }
        "Kardum, Patron of Flames" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Battlefield);
            let a = t.add(db, A, V, Library);
            t.attack(c);
            t.ctr(c, 1);
            assert_eq!(t.amount(A, Exile), 1);
            let b = t.add(db, A, "Murder", Hand);
            t.spell(b, O(c));
            t.held(A, V);
        }
        "Kardur, Doomscourge" => {
            let a = t.add(db, B, BEAR, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.until(|g| g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            assert!(t
                .g
                .clone()
                .submit(B, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
        }
        "Karrthus, Tyrant of Jund" => {
            let a = t.add(db, B, "Shivan Dragon", Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.g.obj(a).controller, A);
            t.has(a, "Haste");
        }
        "Katara, Waterbending Master" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, SH, Hand);
            t.phase(B, Step::Main1);
            t.submit(Action::Pass);
            t.spell(a, P(B));
            t.phase(A, Step::Main1);
            let z = t.lib(A);
            t.attack(c);
            assert_eq!(t.lib(A), z - 1);
            assert_eq!(t.amount(A, Graveyard), 2);
        }
        "Kayla's Kindling" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.life(40, 38);
        }
        "Assault Suit" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            t.equip(c, a);
            t.pt(a, 4, 4);
            t.phase(B, Step::Upkeep);
            assert_eq!(t.g.obj(a).controller, B);
            t.tap(a, false);
        }
        "Keldon Twilight" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            t.up();
            t.end();
            t.dead(A, BEAR);
        }
        "Kenrith's Transformation" => {
            let a = t.add(db, B, DRAKE, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            t.hands(1, 0);
            t.pt(a, 3, 3);
            assert!(t.kind(a, "Elk"));
            assert!(!t.kw(a, "Flying"));
        }
        "Kheru Lich Lord" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Graveyard);
            t.up();
            let a = t.find(A, BAL);
            t.has(a, "Haste");
            t.has(a, "Flying");
            t.has(a, "Trample");
            t.end();
            t.check(t.last(a), Exile);
        }
        "Killer Service" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.tokens("Food", 1);
        }
        "Kindred Discovery" => {
            t.prefer = "Bear";
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let a = t.add(db, A, BEAR, Hand);
            t.cast(a);
            t.hands(1, 0);
            t.next();
            let a = t.find(A, BEAR);
            t.attack(a);
            t.hands(3, 1);
        }
        "Kinsbaile Borderguard" => {
            let a = t.add(db, A, "Knight of Meadowgrain", Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(c, 1);
            let x = t.add(db, A, "Doom Blade", Hand);
            t.spell(x, O(c));
            t.token("Kithkin", 1, 1);
        }
        "Kinscaer Harpoonist" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, DRAKE, Battlefield);
            t.aim = O(a);
            t.attack(c);
            assert!(!t.kw(a, "Flying"));
            t.phase(B, Step::Main1);
            t.has(a, "Flying");
        }
        "Kira Nerys, Firebrand" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Hand);
            t.cast(a);
            let a = t.find(A, BEAR);
            t.pt(a, 3, 3);
            t.phase(B, Step::Main1);
            t.pt(a, 2, 2);
        }
        "Kithkin Brinefarer" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Knight of Meadowgrain", Library);
            t.next();
            assert_eq!(t.count(&t.g.player(A).hand, "Knight of Meadowgrain"), 2);
        }
        "Kithkin Zephyrnaut" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Library);
            t.up();
            t.pt(c, 4, 4);
            t.has(c, "Flying");
            t.has(c, "Vigilance");
        }
        "Astor, Bearer of Blades" => {
            let a = t.add(db, A, AX, Library);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.held(A, AX);
        }
        "Klaw, Master of Sound" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, MEM, Library);
            t.hit(c);
            t.check(t.last(a), Exile);
            t.free(t.last(a));
            t.has(c, "Indestructible");
        }
        "Klothys, God of Destiny" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Graveyard);
            t.next();
            t.life(42, 38);
            t.check(t.last(a), Exile);
        }
        "Knight Rampager" => {
            let c = t.add(db, A, n, Battlefield);
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            assert!(t
                .g
                .clone()
                .submit(A, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
            t.attack(c);
            t.phase(A, Step::Main2);
            let x = t.add(db, A, "Doom Blade", Hand);
            t.spell(x, O(c));
            t.dead(A, n);
            assert!(t.hp(B) < 36);
        }
        "Knowledge and Power" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Preordain", Hand);
            t.cast(a);
            t.life(40, 38);
        }
        "Knuckles the Echidna" => {
            let c = t.add(db, A, n, Battlefield);
            t.hit(c);
            t.tokens("Treasure", 2);
        }
        "Kotose, the Silent Spider" => {
            let a = t.add(db, B, V, Graveyard);
            let b = t.add(db, B, V, Hand);
            let d = t.add(db, B, V, Library);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.amount(B, Exile), 3);
        }
        "Krang, Master Mind" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.hands(4, 0);
        }
        "Krang, the All-Powerful" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Divination", Hand);
            t.cast(a);
            t.ctr(c, 2);
        }
        "Krydle of Baldur's Gate" => {
            let c = t.add(db, A, n, Battlefield);
            t.aim = O(c);
            let a = t.add(db, B, BAL, Battlefield);
            t.attack(c);
            assert!(!t.blocks(c, a));
            t.phase(A, Step::Main2);
            t.life(41, 38);
            assert_eq!(t.lib(B), 29);
        }
        "Kusari-Gama" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Battlefield);
            let b = t.add(db, B, BEAR, Battlefield);
            let d = t.add(db, B, V, Battlefield);
            t.equip(c, a);
            t.attack(a);
            t.block(b, a);
            t.phase(A, Step::Main2);
            t.dead(B, V);
        }
        "Atraxa's Skitterfang" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let a = t.add(db, A, BEAR, Battlefield);
            t.aim = O(a);
            t.count = Some(0);
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.ctr(c, 2);
            t.has(a, "Flying");
        }
        "Kylox, Visionary Inventor" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, SH, Library);
            t.attack(c);
            t.dead(A, BEAR);
            t.life(40, 38);
        }
        "Kynaios and Tiro of Meletis" => {
            let c = t.add(db, A, n, Battlefield);
            t.end();
            t.hands(0, 1);
            assert_eq!(t.g.battlefield.len(), 31);
        }
        "Kyoshi Island Plaza" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.lib(A), 29);
            t.tap(*t.g.battlefield.last().unwrap(), true);
        }
        "Laboratory Drudge" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Think Twice", Graveyard);
            t.free(a);
            t.end();
            t.hands(2, 0);
        }
        "Lara Croft, Tomb Raider" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Boseiju, Who Endures", Graveyard);
            t.attack(c);
            t.check(t.last(a), Exile);
            t.phase(A, Step::Main2);
            assert!(t.can(t.last(a)));
            t.tokens("Treasure", 1);
        }
        "Laughing Jasper Flint" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, MEM, Library);
            let b = t.add(db, B, MEM, Library);
            t.next();
            assert!(t.amount(B, Exile) > 0);
            assert!(t.can(t.last(a)));
        }
        "Lavinia, Azorius Renegade" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, MEM, Hand);
            t.phase(B, Step::Main1);
            t.cast(a);
            t.dead(B, MEM);
        }
        "Lazotep Chancellor" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Rummaging Goblin", Battlefield);
            let b = t.add(db, A, V, Hand);
            t.act(a);
            t.token("Army", 2, 2);
        }
        "Lazotep Sliver" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Muscle Sliver", Battlefield);
            let b = t.add(db, A, "Murder", Hand);
            t.spell(b, O(a));
            t.token("Army", 2, 2);
        }
        "Level Up" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            t.ctr(a, 1);
            t.attack(a);
            t.ctr(a, 2);
        }
        "Aunt May" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Giant Spider", Hand);
            t.cast(a);
            t.life(41, 40);
            let a = t.find(A, "Giant Spider");
            t.pt(a, 3, 5);
        }
        "Lightning, Army of One" => {
            let c = t.add(db, A, n, Battlefield);
            t.hit(c);
            t.life(43, 37);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, P(B));
            t.life(43, 33);
        }
        "Liliana's Contract" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.hands(4, 0);
            t.life(36, 40);
        }
        "Lithoform Blight" => {
            let a = t.find(A, I);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            t.hands(1, 0);
            assert!(!t.kind(a, "Island"));
        }
        "Lo and Li, Twin Tutors" => {
            let a = t.add(db, A, "Environmental Sciences", Library);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.held(A, "Environmental Sciences");
        }
        "Lockjaw, Slobbering Teleporter" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, P(B));
            let a = t.add(db, B, BAL, Battlefield);
            t.attack(c);
            t.ctr(c, 1);
            assert!(!t.blocks(c, a));
        }
        "Loki, the Deceiver" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Green Goblin, Nemesis", Battlefield);
            t.aim = O(a);
            t.attack(c);
            let x = t.all_tokens(A)[0];
            assert!(t.kind(x, "Illusion"));
            t.tap(x, true);
            t.end();
            assert_eq!(t.all_tokens(A).len(), 0);
        }
        "Longhorn Sharpshooter" => {
            let c = t.add(db, A, n, Hand);
            t.act(c);
            t.check(t.last(c), Exile);
            t.life(40, 38);
        }
        "Lost in the Woods" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BEAR, Battlefield);
            let b = t.add(db, A, F, Library);
            t.enemy(a);
            t.phase(B, Step::Main2);
            t.life(40, 40);
            assert_eq!(t.name(*t.g.player(A).library.first().unwrap()), F);
        }
        "Loyal Sentry" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BAL, Battlefield);
            t.enemy(a);
            t.block(c, a);
            t.dead(A, n);
            t.dead(B, BAL);
        }
        "Lucius the Eternal" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BEAR, Battlefield);
            t.aim = O(a);
            let b = t.add(db, A, "Murder", Hand);
            t.spell(b, O(c));
            t.check(t.last(c), Exile);
            let d = t.add(db, A, SH, Hand);
            t.spell(d, O(a));
            t.still(t.last(c));
        }
        "Aurelia, Exemplar of Justice" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Battlefield);
            t.aim = O(a);
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.pt(a, 4, 1);
            t.has(a, "Vigilance");
        }
        "Lumbering Battlement" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, V, Battlefield);
            t.count = Some(2);
            t.all = true;
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.pt(c, 8, 9);
            t.check(t.last(a), Exile);
            t.check(t.last(b), Exile);
        }
        "Lurking Chupacabra" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BEAR, Battlefield);
            let b = t.add(db, A, "Cenote Scout", Hand);
            t.cast(b);
            t.dead(B, BEAR);
        }
        "Lyra, Archangel of Dawn" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Serra Angel", Battlefield);
            let b = t.add(db, A, "Revitalize", Hand);
            t.cast(b);
            t.ctr(a, 1);
            t.ctr(c, 1);
        }
        "MacCready, Lamplight Mayor" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let a = t.add(db, B, BAL, Battlefield);
            t.attack(c);
            t.has(c, "Skulk");
            t.enemy(a);
            t.life(42, 37);
        }
        "Maelstrom Djinn" => {
            let c = t.add(db, A, n, Hand);
            let a = t.flip(c);
            t.ctr(a, 2);
        }
        "Magmatic Sprinter" => {
            let a = t.add(db, A, BEAR, Battlefield);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(a, 2);
            t.end();
            t.held(A, n);
        }
        "Malcator, Purity Overseer" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.token("Golem", 3, 3);
        }
        "Malefic Scythe" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(c, 1);
            let a = t.add(db, A, MEM, Battlefield);
            t.equip(c, a);
            let b = t.add(db, A, SH, Hand);
            t.spell(b, O(a));
            t.ctr(c, 2);
        }
        "Managorger Phoenix" => {
            let a = t.add(db, A, R, Battlefield);
            let c = t.add(db, A, n, Graveyard);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, P(B));
            assert_eq!(t.va(c), 1);
            for _ in 0..4 {
                let v = t.add(db, A, SH, Hand);
                t.spell(v, P(B));
            }
            t.pt(t.find(A, n), 3, 3);
        }
        "Mangara's Equity" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.yes = false;
            t.up();
            t.dead(A, n);
        }
        "Avengers Assemble!" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "The Thing, Ben Grimm", Hand);
            t.cast(a);
            t.end();
            t.hands(1, 0);
        }
        "Manifold Mouse" => {
            let c = t.add(db, A, n, Battlefield);
            t.count = Some(0);
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.has(c, "DoubleStrike");
        }
        "Maralen, Fae Ascendant" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.amount(B, Exile), 2);
        }
        "March of the Canonized" => {
            let c = t.add(db, A, n, Hand);
            t.cast_x(c, 2);
            for z in t.tokens("Vampire", 2) {
                t.has(z, "Lifelink")
            }
        }
        "March of the World Ooze" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, SH, Hand);
            t.submit(Action::Pass);
            t.spell(a, P(A));
            t.token("Elephant", 6, 6);
        }
        "Marit Lage's Slumber" => {
            let c = t.add(db, A, n, Hand);
            t.submit(Action::cast(c, vec![]));
            t.until(|g| g.pending().purpose() == Some(Purpose::Scry));
            t.until(ready);
            t.still(t.find(A, n));
        }
        "Martha Jones" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let z = t.tokens("Clue", 1)[0];
            let a = t.add(db, B, BAL, Battlefield);
            t.act(z);
            t.next();
            t.attack(c);
            let v = t.tokens("Clue", 0);
        }
        "Mawloc" => {
            let a = t.add(db, B, V, Battlefield);
            let c = t.add(db, A, n, Hand);
            t.aim = O(a);
            t.cast_x(c, 3);
            t.check(t.last(a), Exile);
        }
        "Mechanized Production" => {
            let a = t.add(db, A, MEM, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            t.up();
            assert_eq!(t.all_tokens(A).len(), 1);
            assert_eq!(t.name(t.all_tokens(A)[0]), MEM);
        }
        "Melkotian Adjudicator" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Abuna's Chant", Hand);
            t.free(a);
            t.ctr(c, 1);
        }
        "Merfolk Cave-Diver" => {
            let c = t.add(db, A, n, Battlefield);
            let v = t.pow(c);
            let a = t.add(db, A, "Cenote Scout", Hand);
            t.cast(a);
            assert_eq!(t.pow(c), v + 1);
            let a = t.add(db, B, BAL, Battlefield);
            t.attack(c);
            assert!(!t.blocks(c, a));
        }
        "Alaborn Zealot" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BEAR, Battlefield);
            t.enemy(a);
            t.block(c, a);
            t.dead(A, n);
            t.dead(B, BEAR);
        }
        "Aziza, Mage Tower Captain" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, A, BEAR, Battlefield);
            let d = t.add(db, A, MEM, Battlefield);
            let e = t.add(db, A, SH, Hand);
            t.spell(e, P(B));
            t.life(40, 36);
            assert_eq!(t.spell_mana(), 4);
        }
        "Messenger Jays" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(c, 2);
        }
        "Mica, Reader of Ruins" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Battlefield);
            let b = t.add(db, A, SH, Hand);
            t.spell(b, P(B));
            t.life(40, 36);
            t.dead(A, MEM);
        }
        "Midnight Oil" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(c, 7);
            t.next();
            t.ctr(c, 5);
            t.hands(2, 1);
        }
        "Might Makes Right" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Battlefield);
            let b = t.add(db, B, BEAR, Battlefield);
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            assert_eq!(t.g.obj(b).controller, A);
            t.has(b, "Haste");
        }
        "Mikaeus, the Unhallowed" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, V, Battlefield);
            t.enemy(a);
            t.phase(B, Step::Main2);
            t.dead(B, V);
        }
        "Millicent, Restless Revenant" => {
            let c = t.add(db, A, n, Battlefield);
            t.hit(c);
            let z = t.token("Spirit", 1, 1);
            t.has(z, "Flying");
        }
        "Minas Tirith Garrison" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Battlefield);
            t.attack(c);
            t.tap(a, true);
            t.hands(1, 0);
            t.pt(c, 1, 5);
        }
        "Mindcrank" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, P(B));
            assert_eq!(t.lib(B), 28);
        }
        "Mindleech Ghoul" => {
            let a = t.add(db, A, V, Battlefield);
            let a = t.add(db, B, MEM, Hand);
            t.prefer = V;
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(A, V);
            assert_eq!(t.amount(B, Exile), 1);
        }
        "Mindwrack Demon" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.amount(A, Graveyard), 4);
            t.up();
            t.life(36, 40);
        }
        "Backdraft Hellkite" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, SH, Graveyard);
            assert!(!t.can(a));
            t.attack(c);
            assert!(t.can(a));
            let v=t.legal(a).into_iter().find(|a|matches!(a,Action::Cast{choices,..} if choices.targets.iter().flatten().any(|&x|x==P(B)))).unwrap();
            t.run(v);
            t.life(40, 38);
            t.check(t.last(a), Exile);
        }
        "Minister of Pain" => {
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, B, BEAR, Battlefield);
            t.prefer = V;
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(A, V);
            t.pt(b, 1, 1);
        }
        "Mirari" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, P(B));
            t.life(40, 36);
            assert_eq!(t.spell_mana(), 4);
        }
        "Mirari's Wake" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.find(A, R);
            let v =
                t.g.legal_mana_actions(A, &|x| x == a)
                    .into_iter()
                    .next()
                    .unwrap();
            t.run(v);
            assert_eq!(t.g.player(A).pool.total(), 2);
        }
        "Mirkwood Bats" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Raise the Alarm", Hand);
            t.cast(a);
            t.life(40, 38);
        }
        "Mirkwood Trapper" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BAL, Battlefield);
            t.enemy(a);
            t.pt(a, 2, 4);
        }
        "Mirror Golem" => {
            let a = t.add(db, A, SH, Graveyard);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.check(t.last(a), Exile);
            let b = t.add(db, A, SH, Hand);
            assert!(!t.legal(b).iter().any(|v|matches!(v,Action::Cast{choices,..}if choices.targets.iter().flatten().any(|&x|x==O(c)))));
        }
        "Misfortune Teller" => {
            let a = t.add(db, A, V, Graveyard);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.check(t.last(a), Exile);
            t.token("Rogue", 2, 2);
        }
        "Mishra's Self-Replicator" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Hand);
            t.cast(a);
            assert_eq!(t.count(&t.g.battlefield, n), 2);
            assert_eq!(t.all_tokens(A).len(), 1);
        }
        "Mister Hyde, Monster Within" => {
            let c = t.add(db, A, n, Battlefield);
            t.count = Some(0);
            t.up();
            t.ctr(c, 1);
        }
        "Mobilizer Mech" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Battlefield);
            let b = t.add(db, A, "Smuggler's Copter", Battlefield);
            t.aim = O(b);
            t.act(c);
            assert!(t.g.is_creature(b));
            t.phase(B, Step::Main1);
            assert!(!t.g.is_creature(b));
        }
        "Badgermole" => {
            let a = t.find(A, I);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.pt(a, 2, 2);
            t.has(a, "Trample");
        }
        "Mog, Moogle Warrior" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Hand);
            t.end();
            t.dead(A, V);
            t.hands(1, 0);
            let z = t.token("Moogle", 1, 2);
            t.has(z, "Lifelink");
        }
        "Mogis, God of Slaughter" => {
            let c = t.add(db, A, n, Battlefield);
            t.phase(B, Step::Upkeep);
            t.life(40, 38);
        }
        "Moira and Teshar" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Graveyard);
            let b = t.add(db, A, MEM, Hand);
            t.cast(b);
            let a = t.find(A, V);
            t.has(a, "Haste");
            t.end();
            t.check(t.last(a), Exile);
        }
        "Molten Lavamancer" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, P(B));
            let b = t.add(db, A, SH, Hand);
            t.spell(b, P(B));
            t.token("Elemental", 1, 1);
        }
        "Monstrosity of the Lake" => {
            let a = t.add(db, B, BAL, Battlefield);
            let b = t.add(db, B, V, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            for x in [a, b] {
                t.tap(x, true);
                t.ctr(x, 1)
            }
        }
        "Moonring Mirror" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Divination", Hand);
            t.cast(a);
            assert_eq!(t.amount(A, Exile), 2);
            t.hands(2, 0);
        }
        "Moonshadow" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(c, 6);
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, A, SH, Hand);
            t.spell(b, O(a));
            t.ctr(c, 5);
        }
        "Mortal Combat" => {
            let c = t.add(db, A, n, Battlefield);
            for _ in 0..20 {
                t.add(db, A, V, Graveyard);
            }
            t.until(|g| matches!(g.pending(), Decision::GameOver { .. }));
            assert!(matches!(t.g.pending(),Decision::GameOver{winners} if winners==vec![A]));
        }
        "Mortarion, Daemon Primarch" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, P(A));
            t.count = Some(2);
            t.end();
            t.tokens("Warrior", 2);
        }
        "Mu Yanling, Wind Rider" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let z = t.token("Vehicle", 3, 2);
            t.has(z, "Flying");
        }
        "Balefang the Unslayable" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let z = t.all_tokens(B)[0];
            t.pt(z, 5, 5);
            t.tap(z, true);
            t.has(z, "Flying");
        }
        "Mudbutton Clanger" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Raging Goblin", Library);
            t.up();
            t.pt(c, 2, 2);
        }
        "Multani's Presence" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Hand);
            let b = t.add(db, A, "Counterspell", Hand);
            t.submit(Action::cast(a, vec![]));
            t.free(b);
            t.hands(1, 0);
            t.dead(A, V);
        }
        "Myr Prototype" => {
            let c = t.add(db, A, n, Battlefield);
            t.up();
            t.ctr(c, 1);
        }
        "Myrel, Shield of Argive" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Battlefield);
            t.attack(c);
            t.tokens("Soldier", 2);
        }
        "Mysterious Limousine" => {
            let a = t.add(db, B, BAL, Battlefield);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.check(t.last(a), Exile);
            t.next();
            let d = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, B, V, Battlefield);
            t.act(c);
            t.aim = O(b);
            t.attack(c);
            t.still(t.last(a));
            t.check(t.last(b), Exile);
            t.phase(A, Step::Main2);
            let f = t.add(db, A, "Disenchant", Hand);
            t.spell(f, O(c));
            t.still(t.last(b));
        }
        "Mystical Tether" => {
            let a = t.add(db, B, V, Battlefield);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.check(t.last(a), Exile);
            let b = t.add(db, A, "Disenchant", Hand);
            t.spell(b, O(c));
            t.still(t.last(a));
        }
        "Myth Unbound" => {
            let c = t.add(db, A, n, Battlefield);
            let a =
                t.g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
            t.cast(a);
            let a = t.find(A, "Isamaru, Hound of Konda");
            let b = t.add(db, A, SH, Hand);
            t.spell(b, O(a));
            t.hands(1, 0);
        }
        "Nalia de'Arnise" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Soul Warden", Battlefield);
            let b = t.add(db, A, "Willbender", Battlefield);
            let d = t.add(db, A, "Axegrinder Giant", Battlefield);
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.ctr(a, 1);
            t.ctr(b, 1);
            t.ctr(c, 1);
            t.ctr(d, 1);
        }
        "Nascent Metamorph" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BAL, Library);
            t.attack(c);
            t.pt(c, 4, 4);
            t.phase(B, Step::Main1);
            t.pt(c, 1, 1);
        }
        "Nashi, Illusion Gadgeteer" => {
            let a = t.add(db, A, SH, Graveyard);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.held(A, SH);
            t.check(a, Graveyard);
        }
        "Balor" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, AX, Battlefield);
            t.count = Some(1);
            t.attack(c);
            t.dead(B, AX);
        }
        "Nathan Drake, Treasure Hunter" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Library);
            let b = t.add(db, B, MEM, Library);
            t.attack(c);
            let zones = [t.g.obj(t.last(a)).zone, t.g.obj(t.last(b)).zone];
            assert!(zones.contains(&Battlefield) && zones.contains(&Exile));
            t.still(t.find(A, MEM));
        }
        "Near-Death Experience" => {
            let c = t.add(db, A, n, Battlefield);
            t.until(|g| matches!(g.pending(), Decision::GameOver { .. }));
            assert!(matches!(t.g.pending(),Decision::GameOver{winners} if winners==vec![A]));
        }
        "Necrite" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BAL, Battlefield);
            t.aim = O(a);
            t.hit(c);
            t.dead(A, n);
            t.dead(B, BAL);
        }
        "Next of Kin" => {
            let a = t.add(db, A, BAL, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            let d = t.add(db, A, V, Hand);
            let e = t.add(db, A, "Murder", Hand);
            t.spell(e, O(a));
            t.still(t.find(A, V));
        }
        "Nightscape Battlemage" => {
            let a = t.add(db, B, V, Battlefield);
            let c = t.add(db, A, n, Hand);
            t.kick(c);
            t.held(B, V);
        }
        "Nightshade Schemers" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Willbender", Library);
            t.up();
            t.life(40, 38);
        }
        "Nimble Hobbit" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BAL, Battlefield);
            t.count = Some(1);
            t.attack(c);
            t.tap(a, true);
        }
        "Nissa, Worldsoul Speaker" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, F, Hand);
            t.land(a);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 2);
        }
        "Nivix Cyclops" => {
            let c = t.add(db, A, n, Battlefield);
            let z = t.pow(c);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, P(B));
            t.attack(c);
            assert_eq!(t.pow(c), z + 3);
        }
        "Non-Human Cannonball" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, "Doom Blade", Hand);
            t.spell(x, O(c));
            let r = t
                .events
                .iter()
                .find_map(|v| {
                    if let Event::DiceRolled {
                        sides: 6, result, ..
                    } = v
                    {
                        Some(*result)
                    } else {
                        None
                    }
                })
                .unwrap();
            t.life(if r <= 4 { 40 - r } else { 40 }, 40);
        }
        "Barren Glory" => {
            let c = t.add(db, A, n, Battlefield);
            t.until(|g| matches!(g.pending(), Decision::GameOver { .. }));
            assert!(matches!(t.g.pending(),Decision::GameOver{winners} if winners==vec![A]));
        }
        "Oaken Brawler" | "Paperfin Rascal" => {
            let a = t.add(db, A, BAL, Library);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(c, 1);
        }
        "Oathkeeper, Takeno's Daisho" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Indebted Samurai", Battlefield);
            t.equip(c, a);
            let b = t.add(db, A, "Murder", Hand);
            t.spell(b, O(a));
            t.still(t.last(a));
        }
        "Ob Nixilis, Unshackled" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, "Evolving Wilds", Battlefield);
            let b = t.add(db, B, V, Battlefield);
            t.phase(B, Step::Main1);
            t.act(a);
            t.life(40, 30);
            t.dead(B, V);
            t.ctr(c, 1);
        }
        "Ob Nixilis, the Ascended" => {
            let a = t.add(db, B, "Llanowar Elves", Battlefield);
            let c = t.add(db, A, n, Hand);
            t.phase(B, Step::Main1);
            let v =
                t.g.legal_mana_actions(B, &|x| x == a)
                    .into_iter()
                    .next()
                    .unwrap();
            t.run(v);
            t.phase(A, Step::Main1);
            t.cast(c);
            t.dead(B, "Llanowar Elves");
            t.life(41, 40);
            t.end();
            let z = t.token("Angel", 4, 4);
            t.has(z, "Flying");
        }
        "Obeka, Splitter of Seconds" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Phyrexian Arena", Battlefield);
            t.hit(c);
            t.hands(2, 0);
            t.life(38, 38);
        }
        "Obelisk Spider" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, "Centaur Courser", Battlefield);
            t.attack(c);
            t.block(a, c);
            t.phase(A, Step::Main2);
            t.life(41, 39);
            t.pt(a, 2, 2);
        }
        "Oblivious Bookworm" => {
            let c = t.add(db, A, n, Battlefield);
            t.end();
            t.hands(0, 0);
            assert_eq!(t.amount(A, Graveyard), 1);
            assert_eq!(t.lib(A), 29);
        }
        "Obscura Ascendancy" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Hand);
            t.cast(a);
            t.ctr(c, 1);
            let z = t.token("Spirit", 2, 2);
            t.has(z, "Flying");
        }
        "Obsidian Order Operative" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Abuna's Chant", Hand);
            t.free(a);
            t.life(46, 39);
        }
        "Ogre Marauder" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BEAR, Battlefield);
            t.attack(c);
            t.dead(B, BEAR);
        }
        "Barrin, Tolarian Archmage" => {
            let a = t.add(db, A, V, Battlefield);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.held(A, V);
            t.end();
            t.hands(2, 0);
        }
        "Okoye, Mighty and Adored" => {
            let a = t.add(db, A, BEAR, Battlefield);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.ctr(a, 1);
            t.end();
            t.hands(1, 0);
        }
        "Old-Growth Troll" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, "Doom Blade", Hand);
            t.spell(x, O(c));
            let z = t.last(c);
            t.still(z);
            assert!(!t.g.is_creature(z));
            assert!(t.kind(t.g.obj(z).attached_to.unwrap(), "Forest"));
            let a = t.g.obj(z).attached_to.unwrap();
            let x = t
                .legal(a)
                .into_iter()
                .find(|x| matches!(x, Action::Activate { .. }))
                .unwrap();
            t.run(x);
            let k = t.token("Troll", 4, 4);
            t.tap(k, true);
            t.has(k, "Trample");
        }
        "Oran-Rief Ooze" => {
            let a = t.add(db, A, BEAR, Battlefield);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(a, 1);
            t.next();
            t.group(&[a, c]);
            t.ctr(a, 2);
        }
        "Orochi Soul-Reaver" => {
            let c = t.add(db, A, n, Battlefield);
            t.hit(c);
            t.tokens("Treasure", 1);
            assert!(t
                .g
                .battlefield
                .iter()
                .any(|&x| t.g.is_face_down(x) && t.g.obj(x).controller == A));
            assert_eq!(t.lib(B), 29);
        }
        "Orphans of the Wheat" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, BAL, Battlefield);
            t.attack(c);
            t.pt(c, 4, 3);
            t.tap(a, true);
            t.tap(b, true);
        }
        "Overcharged Amalgam" | "Silumgar Sorcerer" => {
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, A, BEAR, Hand);
            let c = t.add(db, A, n, Hand);
            t.prefer = V;
            t.submit(Action::cast(b, vec![]));
            t.cast(c);
            t.dead(A, V);
            t.dead(A, BEAR);
            t.still(t.find(A, n));
        }
        "Overclocked Electromancer" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, "Ornithopter", Battlefield);
            let b = t.add(db, A, G, Hand);
            t.spell(b, O(c));
            t.yes = false;
            t.attack(c);
            t.pt(c, 10, 5);
            t.block(a, c);
            t.phase(A, Step::Main2);
            t.yes = true;
            t.dead(B, "Ornithopter");
            t.next();
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.ctr(c, 1);
        }
        "Overgrowth Elemental" => {
            let a = t.add(db, A, "Air Elemental", Battlefield);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(a, 1);
            let b = t.add(db, A, "Murder", Hand);
            t.spell(b, O(a));
            t.ctr(c, 1);
            t.life(41, 40);
        }
        "Pain for All" => {
            let a = t.add(db, A, BAL, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            t.life(40, 36);
        }
        "Palani's Hatcher" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            for z in t.tokens("Egg", 2) {
                t.pt(z, 0, 1)
            }
        }
        "Basalt Golem" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, "Wall of Stone", Battlefield);
            t.attack(c);
            t.block(a, c);
            t.phase(A, Step::Main2);
            t.dead(B, "Wall of Stone");
            let z = t.all_tokens(B)[0];
            t.pt(z, 0, 2);
            t.has(z, "Defender");
        }
        "Paradox Haze" => {
            let c = t.add(db, A, n, Hand);
            let a = t.add(db, A, "Phyrexian Arena", Battlefield);
            t.spell(c, P(A));
            t.up();
            t.phase(A, Step::Main1);
            t.hands(3, 1);
            t.life(38, 40);
        }
        "Paranormal Analyst" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Library);
            let b = t.add(db, A, V, Library);
            let a = t.add(db, A, "Manifest Dread", Hand);
            t.cast(a);
            t.hands(1, 0);
        }
        "Part in Friendship" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, A, BEAR, Library);
            let d = t.add(db, A, SH, Hand);
            t.spell(d, O(a));
            t.still(t.find(A, BEAR));
        }
        "Party Thrasher" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, SH, Hand);
            let a = t.add(db, A, MEM, Library);
            let b = t.add(db, A, MEM, Library);
            let d = t.add(db, A, MEM, Library);
            t.next();
            assert_eq!(t.amount(A, Exile), 2);
            assert!(t.g.player(A).exile.iter().any(|&x| t.can(x)));
        }
        "Patrolling Peacemaker" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let a = t.add(db, B, SH, Hand);
            t.phase(B, Step::Main1);
            t.spell(a, P(A));
            t.ctr(c, 3);
        }
        "Pearl-Ear, Imperial Advisor" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, "Holy Strength", Hand);
            t.spell(b, O(a));
            t.hands(0, 0);
            let d = t.add(db, A, "Holy Strength", Hand);
            t.spell(d, O(a));
            t.hands(1, 0);
        }
        // Effect is perpetual. Check cleanup, then a second entry after dying.
        "Perennial Gravewarden" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.pt(c, 2, 2);
            t.phase(B, Step::Main1);
            t.pt(c, 2, 2);
            t.next();
            let a = t.add(db, A, V, Hand);
            t.cast(a);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, O(c));
            t.dead(A, n);
            t.end();
            let z = t.last(c);
            t.tap(z, true);
            t.pt(z, 3, 3);
        }
        "Perforating Artist" => {
            let c = t.add(db, A, n, Battlefield);
            let v = t.pow(c);
            t.hit(c);
            t.end();
            t.life(40, 37 - v);
        }
        "Phantasmal Sphere" => {
            let c = t.add(db, A, n, Battlefield);
            t.up();
            t.ctr(c, 1);
            t.yes = false;
            t.up();
            t.dead(A, n);
            assert_eq!(t.all_tokens(B).len(), 1);
            let z = t.all_tokens(B)[0];
            t.pt(z, 2, 2);
            t.has(z, "Flying");
        }
        "Batroc the Leaper" => {
            let c = t.add(db, A, n, Hand);
            let mut a = Action::cast(c, vec![]);
            if let Action::Cast { choices, .. } = &mut a {
                choices.times = 1
            };
            t.run(a);
            let a = t.find(A, n);
            t.ctr(a, 1);
            assert_eq!(t.hp(B), 40 - t.pow(a));
        }
        "Phantom Steed" => {
            let a = t.add(db, A, BEAR, Battlefield);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.check(t.last(a), Exile);
            t.next();
            t.attack(c);
            let z = t.token("Bear", 2, 2);
            t.tap(z, true);
        }
        "Phoenix of Iteration" => {
            let c = t.add(db, A, n, Battlefield);
            let z = t.pow(c);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, P(B));
            t.phase(B, Step::Main1);
            assert_eq!(t.pow(c), z + 1);
        }
        "Phyrexian Ingester" => {
            let a = t.add(db, B, BAL, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.check(t.last(a), Exile);
            t.pt(c, 7, 7);
        }
        "Pick Up the Pace" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, "Raging Goblin", Hand);
            t.cast(x);
            let a = t.find(A, "Raging Goblin");
            t.attack(a);
            t.phase(A, Step::Main2);
            assert_eq!(t.amount(A, Exile), 1);
            assert!(t.can(t.g.player(A).exile[0]));
        }
        "Plane-Merge Elf" => {
            let c = t.add(db, A, n, Battlefield);
            t.up();
            t.token("Elf", 2, 2);
        }
        "Platypus-Bear" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.amount(A, Graveyard), 2);
        }
        "Porcelain Zealot" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            t.aim = O(a);
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.pt(a, 3, 3);
        }
        "Pre-War Formalwear" => {
            let a = t.add(db, A, V, Graveyard);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let z = t.last(a);
            t.pt(z, 4, 3);
            assert_eq!(t.g.obj(c).attached_to, Some(z));
            let b = t.add(db, A, BEAR, Battlefield);
            t.equip(c, b);
            t.pt(b, 4, 4);
            t.has(b, "Vigilance");
        }
        "Preacher of the Schism" => {
            let c = t.add(db, A, n, Battlefield);
            t.attack(c);
            let x = t.token("Vampire", 1, 1);
            t.has(x, "Lifelink");
            t.hands(1, 0);
            t.life(39, 40);
        }
        "Precursor Golem" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.tokens("Golem", 2);
            let a = t.add(db, A, G, Hand);
            t.spell(a, O(c));
            for z in t.tokens("Golem", 2) {
                t.pt(z, 6, 6)
            }
        }
        "Bazaar of Wonders" => {
            let a = t.add(db, A, V, Graveyard);
            let a = t.add(db, B, BAL, Graveyard);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.amount(A, Exile), 1);
            assert_eq!(t.amount(B, Exile), 1);
            let a = t.add(db, A, BEAR, Hand);
            t.cast(a);
            let b = t.add(db, A, BEAR, Hand);
            t.cast(b);
            t.dead(A, BEAR);
        }
        "Preston Garvey, Minuteman" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.find(A, I);
            t.aim = O(a);
            t.mana(a);
            t.attack(c);
            t.tap(a, false);
            assert_eq!(t.g.obj(t.all_tokens(A)[0]).attached_to, Some(a));
        }
        "Primal Adversary" => {
            t.count = Some(1);
            let a = t.find(A, I);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(c, 1);
            assert!(t.g.is_creature(a));
        }
        "Primal Prayers" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 2);
        }
        "Primitive Etchings" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Library);
            t.next();
            t.hands(2, 1);
        }
        "Primo, the Unbounded" => {
            let c = t.add(db, A, n, Hand);
            t.cast_x(c, 2);
            t.next();
            let a = t.find(A, n);
            t.hit(a);
            t.token("Fractal", 4, 4);
        }
        "Primordial Ooze" => {
            let c = t.add(db, A, n, Battlefield);
            t.yes = false;
            t.up();
            t.ctr(c, 1);
            t.tap(c, true);
            t.life(39, 39);
        }
        "Prince of Thralls" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, V, Battlefield);
            t.yes = false;
            let b = t.add(db, A, SH, Hand);
            t.spell(b, O(a));
            t.still(t.find(A, V));
        }
        "Provisions Merchant" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.tokens("Food", 1);
            t.next();
            let v = t.pow(c);
            t.attack(c);
            t.tokens("Food", 0);
            assert_eq!(t.pow(c), v + 1);
            t.has(c, "Trample");
        }
        "Psychic Allergy" => {
            let a = t.add(db, B, "Raging Goblin", Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.phase(B, Step::Upkeep);
            t.life(40, 39);
        }
        "Psychic Overload" | "Ringing Strike Mastery" | "Singing Bell Strike" => {
            let a = t.add(db, B, BEAR, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            t.tap(a, true);
            t.phase(B, Step::Main1);
            t.tap(a, true);
        }
        "Aloe Alchemist" => {
            let c = t.add(db, A, n, Hand);
            let a = t.add(db, A, BEAR, Battlefield);
            t.aim = O(a);
            t.act(c);
            t.check(t.last(c), Exile);
            t.pt(a, 5, 4);
            t.has(a, "Trample");
        }
        "Bearer of Silence" => {
            let a = t.add(db, B, V, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(B, V);
        }
        "Psychogenic Probe" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Evolving Wilds", Battlefield);
            t.act(a);
            t.life(38, 40);
        }
        "Pyromancer's Swath" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Hand);
            let b = t.add(db, A, SH, Hand);
            t.spell(b, P(B));
            t.life(40, 36);
            t.end();
            t.dead(A, V);
        }
        "Qarsi Sadist" => {
            let a = t.add(db, A, V, Battlefield);
            t.prefer = V;
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(A, V);
            t.life(42, 38);
        }
        "Rabble Rousing" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, A, BEAR, Battlefield);
            t.group(&[a, b]);
            t.tokens("Citizen", 2);
        }
        "Raddic, Tal Zealot" => {
            let c = t.add(db, A, n, Battlefield);
            let before_targets = t.g.clone();
            let other = t.add(db, A, "Runeclaw Bear", Battlefield);
            let own = t.add(db, A, "Path to Exile", Hand);
            let white = t.add(db, B, "Path to Exile", Hand);
            t.add(db, B, "Swamp", Battlefield);
            let black = t.add(db, B, "Murder", Hand);
            let red = t.add(db, B, "Shock", Hand);
            let target = |source, id| Action::cast(source, vec![mtg_engine::Target::Object(id)]);
            assert!(t.g.check_action(A, &target(own,c)).is_ok());
            let mut reply = t.g.clone();
            reply.submit(A,Action::Pass).unwrap();
            for spell in [white, black] {
                assert!(reply.check_action(B,&target(spell,other)).is_ok());
                assert!(reply.check_action(B,&target(spell,c)).is_err());
            }
            assert!(reply.check_action(B,&target(red,c)).is_ok());
            t.g = before_targets;
            let a = t.add(db, A, "White Knight", Battlefield);
            t.attack(a);
            t.hands(1, 0);
        }
        "Rakshasa Gravecaller" => {
            let a = t.add(db, A, V, Battlefield);
            t.prefer = V;
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(A, V);
            for z in t.tokens("Zombie", 2) {
                t.pt(z, 2, 2)
            }
        }
        "Rampaging Geoderm" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            t.aim = O(a);
            t.attack(a);
            t.pt(a, 3, 3);
        }
        "Ravener" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let c = t.add(db, A, n, Hand);
            t.aim = O(a);
            t.cast_x(c, 3);
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            assert!(t
                .g
                .clone()
                .submit(A, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
        }
        "Rayne, Academy Chancellor" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, SH, Hand);
            t.phase(B, Step::Main1);
            t.spell(a, P(A));
            t.hands(1, 1);
        }
        "Razzle-Dazzler" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BAL, Battlefield);
            let a = t.add(db, A, MEM, Hand);
            t.cast(a);
            t.ctr(c, 0);
            let b = t.add(db, A, V, Hand);
            t.cast(b);
            t.ctr(c, 1);
            t.attack(c);
            assert!(!t.blocks(c, a));
        }
        "Behemoth of Vault 0" => {
            let a = t.add(db, B, AX, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.aim = O(a);
            let x = t.add(db, A, "Doom Blade", Hand);
            t.spell(x, O(c));
            t.dead(B, AX);
        }
        "Reaper's Scythe" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, P(B));
            t.end();
            t.ctr(c, 1);
            let z = t.g.obj(c).attached_to.unwrap();
            assert!(t.kind(z, "Assassin"));
            t.next();
            let b = t.add(db, A, BEAR, Battlefield);
            t.equip(c, b);
            t.pt(b, 3, 3);
            assert!(t.kind(b, "Assassin"));
        }
        "Reaver Titan" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Battlefield);
            t.act(c);
            t.attack(c);
            t.life(40, 35);
            t.tap(a, true);
        }
        "Recruit Instructor" => {
            let c = t.add(db, A, n, Battlefield);
            let b = t.add(db, A, G, Hand);
            t.spell(b, O(c));
            t.token("Mouse", 1, 1);
            t.attack(c);
            t.hands(1, 0);
        }
        "Reflective Golem" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, G, Hand);
            t.spell(a, O(c));
            t.pt(c, 8, 9);
        }
        "Relic Ward" => {
            let a = t.add(db, A, AX, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            t.has(a, "Shroud");
            t.phase(B, Step::Main1);
            t.still(t.find(A, n));
        }
        "Rendmaw, Creaking Nest" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.tokens("Bird", 1);
            assert_eq!(t.all_tokens(B).len(), 1);
        }
        "Reno and Rude" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, B, MEM, Library);
            t.hit(c);
            t.dead(A, V);
            t.check(t.last(b), Exile);
            assert!(t.can(t.last(b)));
        }
        "Rent Is Due" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Battlefield);
            let b = t.add(db, A, V, Battlefield);
            t.end();
            t.still(c);
            t.tap(a, true);
            t.tap(b, true);
            t.hands(1, 0);
        }
        "Repentant Vampire" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, "Sage Owl", Battlefield);
            t.attack(c);
            t.block(a, c);
            t.phase(A, Step::Main2);
            t.ctr(c, 1);
        }
        "Replication Specialist" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, AX, Hand);
            t.cast(a);
            assert_eq!(t.all_tokens(A).len(), 1);
            assert_eq!(t.count(&t.g.battlefield, AX), 2);
        }
        "Bejeweled Warg" => {
            let c = t.add(db, A, n, Battlefield);
            t.count = Some(1);
            t.hit(c);
            t.tokens("Treasure", 1);
        }
        "Repository Skaab" => {
            let a = t.add(db, A, V, Battlefield);
            t.prefer = V;
            let a = t.add(db, A, SH, Graveyard);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(A, V);
            t.held(A, SH);
        }
        "Resplendent Marshal" => {
            let a = t.add(db, A, V, Graveyard);
            let b = t.add(db, A, V, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.check(t.last(a), Exile);
            t.ctr(b, 1);
        }
        "Rhuk, Hexgold Nabber" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Battlefield);
            let b = t.add(db, A, AX, Battlefield);
            t.equip(b, a);
            t.attack(a);
            assert_eq!(t.g.obj(b).attached_to, Some(c));
        }
        "Righteous Valkyrie" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Serra Angel", Hand);
            t.cast(a);
            t.life(46, 40);
        }
        "Ringskipper" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Library);
            let b = t.add(db, A, SH, Hand);
            t.spell(b, O(c));
            t.held(A, n);
        }
        "Riptide Entrancer" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, B, BAL, Battlefield);
            t.aim = O(b);
            t.hit(c);
            t.dead(A, n);
            assert_eq!(t.g.obj(b).controller, A);
        }
        "Rising Waters" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.find(A, I);
            let b = t.find(A, W);
            t.mana(a);
            let v =
                t.g.legal_mana_actions(A, &|x| x == b)
                    .into_iter()
                    .next()
                    .unwrap();
            t.run(v);
            t.prefer = I;
            t.up();
            assert!(t.g.obj(a).tapped != t.g.obj(b).tapped);
        }
        "Risky Move" => {
            let c = t.add(db, A, n, Battlefield);
            t.phase(B, Step::Upkeep);
            assert_eq!(t.g.obj(c).controller, B);
        }
        "Risona, Asari Commander" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, V, Battlefield);
            t.hit(c);
            t.has(c, "Indestructible");
            t.enemy(a);
            t.phase(B, Step::Main2);
            assert!(!t.kw(c, "Indestructible"));
        }
        "Benalish Knight-Counselor" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            t.attack(c);
            t.tap(a, true);
            t.phase(A, Step::Main2);
            let a = t.add(db, A, V, Hand);
            t.cast(a);
            let a = t.find(A, V);
            t.pt(a, 3, 2);
        }
        "Rite of Passage" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Battlefield);
            let d = t.add(db, A, SH, Hand);
            t.spell(d, O(a));
            t.pt(a, 5, 5);
        }
        "Robot Chicken" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Hand);
            t.cast(a);
            t.token("Egg", 0, 1);
        }
        "Roc Hatchling" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(c, 4);
            t.up();
            t.ctr(c, 3);
        }
        "Rok-Tahk, Budding Scientist" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let z = t.token("Ooze", 0, 1);
            assert!(t.kind(z, "Slug"));
        }
        "Rooting Kavu" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Graveyard);
            let x = t.add(db, A, "Doom Blade", Hand);
            t.spell(x, O(c));
            t.check(t.last(c), Exile);
            t.check(t.last(a), Library);
        }
        "Rose Tyler" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Chronozoa", Battlefield);
            t.g.dev(mtg_engine::DevOp::Counters {
                card: a,
                kind: mtg_engine::card::CounterKind::Named("TIME".into()),
                delta: 3,
            })
            .unwrap();
            t.attack(c);
            t.ctr(c, 1);
            t.pt(c, 3, 3);
        }
        "Roshan, Hidden Magister" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Willbender", Hand);
            t.flip(a);
            t.life(39, 40);
            t.hands(1, 0);
        }
        "Rosie Cotton of South Lane" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.tokens("Food", 1);
            t.pt(a, 3, 3);
        }
        "Rotisserie Elemental" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Library);
            t.hit(c);
            t.dead(A, n);
            t.check(t.last(a), Exile);
            assert!(t.can(t.last(a)));
        }
        "Rune of Flight" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            t.hands(1, 0);
            t.has(a, "Flying");
        }
        "Beorn the Fierce" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, V, Battlefield);
            t.aim = O(b);
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            assert!(t.kind(b, "Bear"));
            t.has(b, "Trample");
            t.pt(a, 4, 4);
            t.hands(2, 0);
        }
        "Rune of Might" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            t.hands(1, 0);
            t.pt(a, 3, 3);
            t.has(a, "Trample");
        }
        "Rune of Mortality" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            t.hands(1, 0);
            t.has(a, "Deathtouch");
        }
        "Rune of Speed" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            t.hands(1, 0);
            t.pt(a, 3, 2);
            t.has(a, "Haste");
        }
        "Rune of Sustenance" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            t.hands(1, 0);
            t.has(a, "Lifelink");
        }
        "Ruxa, Patient Professor" => {
            let a = t.add(db, A, BEAR, Graveyard);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.held(A, BEAR);
            t.next();
            let a = t.add(db, A, BAL, Graveyard);
            t.attack(c);
            t.held(A, BAL);
        }
        "Safana, Calimport Cutthroat" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Tomb of Horrors Adventurer", Hand);
            t.cast(a);
            t.end();
            t.tokens("Treasure", 1);
        }
        "Salvation Swan" => {
            let a = t.add(db, A, BEAR, Battlefield);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.check(t.last(a), Exile);
            t.end();
            t.still(t.last(a));
        }
        "Sample Collector" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Graveyard);
            t.attack(c);
            t.ctr(c, 1);
            t.check(t.last(a), Exile);
        }
        "Sarek, Federation Ambassador" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, A, MEM, Battlefield);
            let d = t.add(db, A, BEAR, Battlefield);
            let e = t.add(db, A, DRAKE, Battlefield);
            let f = t.add(db, A, ZOMBIE, Battlefield);
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.hands(1, 0);
        }
        "Sarinth Steelseeker" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Hand);
            t.cast(a);
            t.hands(1, 0);
        }
        "Biblioplex Kraken" => {
            let c = t.add(db, A, n, Hand);
            t.submit(Action::cast(c, vec![]));
            t.until(|g| g.pending().purpose() == Some(Purpose::Scry));
            t.until(ready);
            t.next();
            let c = t.find(A, n);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, B, BAL, Battlefield);
            t.prefer = BEAR;
            t.attack(c);
            t.held(A, BEAR);
            assert!(!t.blocks(c, b));
        }
        "Sarulf, Realm Eater" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, V, Battlefield);
            let b = t.add(db, A, SH, Hand);
            t.spell(b, O(a));
            t.ctr(c, 1);
        }
        "Saskia the Unyielding" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let a = t.add(db, A, BEAR, Battlefield);
            t.hit(a);
            t.life(38, 38);
        }
        "Satya, Aetherflux Genius" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Battlefield);
            t.attack(c);
            let z = t.all_tokens(A)[0];
            t.pt(z, 4, 4);
            t.tap(z, true);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 2);
            t.end();
            assert_eq!(t.all_tokens(A).len(), 0);
        }
        "Savra, Queen of the Golgari" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Mogg Fanatic", Battlefield);
            let b = t.add(db, A, "Sakura-Tribe Elder", Battlefield);
            t.act(b);
            t.dead(A, "Sakura-Tribe Elder");
            t.life(42, 40);
        }
        "Scheming Aspirant" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Arcbound Worker", Hand);
            t.cast(a);
            let a = t.add(db, A, "Contentious Plan", Hand);
            t.cast(a);
            t.life(42, 38);
        }
        "Scythecat Cub" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            t.aim = O(a);
            let b = t.add(db, A, F, Hand);
            t.land(b);
            t.ctr(a, 1);
        }
        "Sea Gate Stormcaller" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, P(B));
            t.life(40, 36);
        }
        "Security Blockade" => {
            let a = t.find(A, W);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            let z = t.token("Knight", 2, 2);
            t.has(z, "Vigilance");
        }
        "Sefris of the Hidden Ways" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, A, SH, Hand);
            t.spell(b, O(a));
            assert!(t
                .events
                .iter()
                .any(|v| matches!(v, Event::Scried { player: A, .. })));
        }
        "Segovian Sword" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let z = t.token("Squid", 1, 1);
            t.has(z, "Skulk");
            assert_eq!(t.g.obj(c).attached_to, Some(z));
            let b = t.add(db, A, BEAR, Battlefield);
            t.equip(c, b);
            t.pt(b, 4, 4);
            t.has(b, "Skulk");
        }
        "Bilbo, Thief in the Night" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Graveyard);
            t.attack(c);
            t.still(t.find(A, MEM));
        }
        "Selfless Police Captain" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(c, 1);
            let a = t.add(db, A, V, Battlefield);
            t.aim = O(a);
            let b = t.add(db, A, "Murder", Hand);
            t.spell(b, O(c));
            t.ctr(a, 1);
        }
        "Selfless Squire" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, P(A));
            t.life(40, 40);
            t.ctr(c, 2);
        }
        "Semblance Scanner" => {
            let c = t.add(db, A, n, Battlefield);
            t.hit(c);
            t.held(A, n);
        }
        "Senator Peacock" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Battlefield);
            let b = t.add(db, A, BEAR, Battlefield);
            let d = t.add(db, B, BAL, Battlefield);
            t.aim = O(b);
            t.act(a);
            t.dead(A, MEM);
            t.attack(b);
            assert!(!t.blocks(b, d));
        }
        "Sensation Gorger" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Raging Goblin", Library);
            t.up();
            t.hands(4, 4);
        }
        "Sentinel of Lost Lore" => {
            let a = t.add(db, B, V, Graveyard);
            t.count = Some(2);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.check(t.last(a), Exile);
        }
        "Sentry Oak" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Library);
            let v = t.pow(c);
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            assert_eq!(t.pow(c), v + 2);
            assert!(!t.kw(c, "Defender"));
        }
        "Servant of the Stinger" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, P(B));
            t.hit(c);
            t.dead(A, n);
            t.hands(1, 0);
        }
        "Seven of Nine" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Abuna's Chant", Hand);
            t.free(a);
            t.hands(1, 0);
        }
        "Sewer Nemesis" => {
            let a = t.add(db, A, MEM, Graveyard);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.pt(c, 1, 1);
            let a = t.add(db, A, V, Hand);
            t.cast(a);
            t.pt(c, 2, 2);
            assert_eq!(t.lib(A), 29);
        }
        "Bioengineered Future" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.tokens("Lander", 1);
            let a = t.add(db, A, I, Hand);
            t.land(a);
            let b = t.add(db, A, V, Hand);
            t.cast(b);
            let a = t.find(A, V);
            t.ctr(a, 1);
        }
        "Shadow of the Goblin" => {
            let c = t.add(db, A, n, Battlefield);
            t.next();
            t.hands(1, 1);
            assert_eq!(t.amount(A, Graveyard), 1);
        }
        "Shadow, Mysterious Assassin" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let v = t.pow(c);
            t.hit(c);
            t.dead(A, BEAR);
            t.hands(2, 0);
            t.life(40, 38 - v);
        }
        "Shadowed Caravel" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Cenote Scout", Hand);
            t.cast(a);
            t.ctr(c, 1);
        }
        "Shambling Swarm" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BAL, Battlefield);
            t.aim = O(a);
            let b = t.add(db, A, "Murder", Hand);
            t.spell(b, O(c));
            t.pt(a, 1, 1);
        }
        "Shaun, Father of Synths" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Krenko, Mob Boss", Battlefield);
            t.attack(a);
            let z = t.token("Synth", 3, 3);
            t.tap(z, true);
            t.phase(A, Step::Main2);
            let x = t.add(db, A, "Doom Blade", Hand);
            t.spell(x, O(c));
            t.tokens("Synth", 0);
        }
        "She-Hulk, Wallbreaker" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BAL, Battlefield);
            t.attack(c);
            t.block(a, c);
            t.ctr(c, 1);
        }
        "Shimmering Efreet" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BEAR, Battlefield);
            t.next();
            assert!(t.g.is_phased_out(c));
            t.aim = O(a);
            t.next();
            assert!(t.g.is_phased_out(a));
        }
        "Shoal Serpent" => {
            let c = t.add(db, A, n, Battlefield);
            t.has(c, "Defender");
            let a = t.add(db, A, I, Hand);
            t.land(a);
            assert!(!t.kw(c, "Defender"));
        }
        "Shoreline Scout" => {
            let a = t.add(db, A, I, Hand);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.check(t.last(a), Exile);
            t.held(A, "Tropical Island");
        }
        "Shriekwood Devourer" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let a = t.find(A, F);
            t.mana(a);
            t.attack(c);
            t.tap(a, false);
        }
        "Biovisionary" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, n, Battlefield);
            let b = t.add(db, A, n, Battlefield);
            let d = t.add(db, A, n, Battlefield);
            t.until(|g| matches!(g.pending(), Decision::GameOver { .. }));
            assert!(matches!(t.g.pending(),Decision::GameOver{winners} if winners==vec![A]));
        }
        "Shrouded Serpent" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BAL, Battlefield);
            t.yes = false;
            t.attack(c);
            assert!(!t.blocks(c, a));
        }
        "Sidisi's Faithful" => {
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, B, BAL, Battlefield);
            t.prefer = V;
            t.aim = O(b);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(A, V);
            t.held(B, BAL);
        }
        "Sierra, Nuka's Biggest Fan" => {
            let c = t.add(db, A, n, Battlefield);
            t.hit(c);
            t.ctr(c, 1);
            let z = t.tokens("Food", 1)[0];
            let v = t.pow(c);
            t.aim = O(c);
            t.act(z);
            assert_eq!(t.pow(c), v + 1);
        }
        "Sigil of Myrkul" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            for _ in 0..4 {
                t.add(db, A, V, Graveyard);
            }
            t.aim = O(a);
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.pt(a, 3, 3);
            t.has(a, "Deathtouch");
            assert_eq!(t.amount(A, Graveyard), 5);
        }
        "Silent Hallcreeper" => {
            let c = t.add(db, A, n, Battlefield);
            t.count = Some(0);
            t.hit(c);
            t.ctr(c, 2);
        }
        "Silumgar Butcher" => {
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, B, BEAR, Battlefield);
            t.prefer = V;
            t.aim = O(b);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(A, V);
            t.dead(B, BEAR);
        }
        "Silverquill Silencer" => {
            let c = t.add(db, A, n, Hand);
            t.submit(Action::cast(c, vec![]));
            t.until(|g| matches!(g.pending(), Decision::NameCard { .. }));
            t.run(Action::NameCard {
                name: MEM.to_string(),
            });
            let a = t.add(db, B, MEM, Hand);
            t.phase(B, Step::Main1);
            t.cast(a);
            t.hands(1, 1);
            t.life(40, 37);
        }
        "Siona, Captain of the Pyleas" => {
            let a = t.add(db, A, "Holy Strength", Library);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.held(A, "Holy Strength");
            let a = t.add(db, A, "Holy Strength", Hand);
            t.spell(a, O(c));
            t.token("Soldier", 1, 1);
        }
        "Birthing Ritual" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, A, BEAR, Library);
            t.end();
            t.dead(A, V);
            t.still(t.find(A, BEAR));
        }
        "Sisterhood of Karn" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(c, 1);
            let a = t.add(db, A, "Think Twice", Graveyard);
            t.free(a);
            t.ctr(c, 2);
        }
        "Sizzling Soloist" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, B, BAL, Battlefield);
            let d = t.add(db, A, V, Hand);
            t.cast(d);
            t.attack(a);
            assert!(!t.blocks(a, b));
        }
        "Skrelv's Hive" => {
            let c = t.add(db, A, n, Battlefield);
            t.up();
            t.life(39, 40);
            t.token("Mite", 1, 1);
        }
        "Skullcage" => {
            let c = t.add(db, A, n, Battlefield);
            t.phase(B, Step::Upkeep);
            t.life(40, 38);
        }
        "Slow Motion" => {
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            t.yes = false;
            t.up();
            t.dead(A, V);
            t.held(A, n);
        }
        "Smogbelcher Chariot" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Battlefield);
            t.act(c);
            t.attack(c);
            assert!(["Menace", "Deathtouch", "Lifelink"]
                .iter()
                .any(|k| t.kw(a, k)));
        }
        "Sméagol, Helpful Guide" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Battlefield);
            let d = t.add(db, A, SH, Hand);
            t.spell(d, O(a));
            t.end();
            assert_eq!(t.lib(B), 29);
            assert_eq!(
                t.g.battlefield
                    .iter()
                    .filter(|&&z| t.g.obj(z).tapped && t.g.obj(z).controller == A)
                    .count(),
                2
            );
        }
        "Soaring Thought-Thief" => {
            let c = t.add(db, A, n, Battlefield);
            t.attack(c);
            assert_eq!(t.lib(B), 28);
        }
        "Sol'Kanar the Tainted" => {
            let c = t.add(db, A, n, Battlefield);
            t.count = Some(1);
            t.end();
            t.life(42, 38);
        }
        "Soldevi Golem" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, V, Battlefield);
            t.attack(c);
            t.enemy(a);
            t.phase(A, Step::Upkeep);
            t.tap(a, false);
            t.tap(c, false);
        }
        "Alora, Merry Thief" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, B, BAL, Battlefield);
            t.aim = O(a);
            t.attack(a);
            assert!(!t.blocks(a, b));
            t.end();
            t.held(A, BEAR);
        }
        "Bitterheart Witch" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Curse of Unbinding", Library);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, O(c));
            t.dead(A, n);
            assert_eq!(t.g.curses_on(B), vec![t.find(A, "Curse of Unbinding")]);
        }
        "Songbirds' Blessing" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            let d = t.add(db, A, "Holy Strength", Library);
            t.aim = O(a);
            t.attack(a);
            t.still(t.find(A, "Holy Strength"));
            t.pt(a, 3, 4);
        }
        "Sorcerer's Broom" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Evolving Wilds", Battlefield);
            t.act(a);
            assert_eq!(t.count(&t.g.battlefield, n), 2);
        }
        "Soul-Strike Technique" => {
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            t.has(a, "Vigilance");
            let d = t.add(db, A, "Murder", Hand);
            t.spell(d, O(a));
            assert!(t.g.is_face_down(*t.g.battlefield.last().unwrap()));
        }
        "Soulcatchers' Aerie" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Sage Owl", Battlefield);
            let b = t.add(db, A, SH, Hand);
            t.spell(b, O(a));
            t.ctr(c, 1);
        }
        "Sourbread Auntie" => {
            let a = t.add(db, A, BAL, Battlefield);
            t.aim = O(a);
            t.prefer = BAL;
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.pt(a, 2, 2);
            t.tokens("Goblin", 2);
        }
        "Southern Air Temple" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(a, 1);
        }
        "Sovereign Okinec Ahau" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, G, Hand);
            t.spell(b, O(a));
            t.attack(c);
            t.ctr(a, 3);
            t.pt(a, 8, 8);
        }
        "Sovereigns of Lost Alara" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, "Holy Strength", Library);
            t.attack(a);
            t.still(t.find(A, "Holy Strength"));
            t.pt(a, 4, 5);
        }
        "Spawnbroker" => {
            let a = t.add(db, A, BAL, Battlefield);
            let b = t.add(db, B, V, Battlefield);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.g.obj(a).controller, B);
            assert_eq!(t.g.obj(b).controller, A);
        }
        "Speed, Young Avenger" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BAL, Battlefield);
            t.aim = O(c);
            let a = t.add(db, A, AX, Hand);
            t.cast(a);
            t.attack(c);
            assert!(!t.blocks(c, a));
        }
        "Black Widow, Super Spy" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, MEM, Library);
            t.hit(c);
            t.ctr(c, 1);
            t.check(t.last(a), Exile);
        }
        "Speedball, New Warrior" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            t.aim = O(a);
            let b = t.add(db, A, G, Hand);
            t.run(Action::cast(b, vec![O(c)]));
            t.pt(c, 4, 4);
            t.pt(a, 5, 5);
        }
        "Spell Queller" => {
            let a = t.add(db, A, BEAR, Hand);
            let c = t.add(db, A, n, Hand);
            t.submit(Action::cast(a, vec![]));
            t.cast(c);
            t.check(t.last(a), Exile);
            let c = t.find(A, n);
            let b = t.add(db, A, "Murder", Hand);
            t.spell(b, O(c));
            t.still(t.last(a));
        }
        "Spellbinder" => {
            let a = t.add(db, A, SH, Hand);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.check(t.last(a), Exile);
            let a = t.add(db, A, BEAR, Battlefield);
            t.equip(c, a);
            t.hit(a);
            t.life(40, 36);
        }
        "Spellbinding Soprano" => {
            let c = t.add(db, A, n, Battlefield);
            t.attack(c);
            let x = t.add(db, A, "Divination", Hand);
            let z = t.spell_mana();
            t.phase(A, Step::Main2);
            t.cast(x);
            assert_eq!(t.spell_mana(), z + 2);
            t.hands(2, 0);
        }
        "Sphere of Annihilation" => {
            let c = t.add(db, A, n, Hand);
            t.cast_x(c, 2);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, B, BAL, Battlefield);
            let d = t.add(db, A, V, Graveyard);
            t.up();
            t.check(t.last(a), Exile);
            t.check(t.last(d), Exile);
            t.still(b);
            t.check(t.last(c), Exile);
        }
        "Sphinx of Foresight" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Library);
            t.phase(B, Step::Main1);
            t.until(|g| g.pending().purpose() == Some(Purpose::Scry));
            assert_eq!(t.g.step, Step::Upkeep);
        }
        "Spider-Verse" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Think Twice", Graveyard);
            t.free(a);
            t.hands(2, 0);
        }
        "Spirit of Resilience" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Think Twice", Graveyard);
            t.free(a);
            t.ctr(c, 1);
        }
        "Spirit-Sister's Call" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, BAL, Graveyard);
            t.aim = O(b);
            t.prefer = BEAR;
            t.end();
            t.dead(A, BEAR);
            t.still(t.find(A, BAL));
        }
        "Spitting Slug" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BAL, Battlefield);
            t.attack(c);
            t.block(a, c);
            t.has(c, "FirstStrike");
        }
        "Blaster Hulk" => {
            let c = t.add(db, A, n, Battlefield);
            t.attack(c);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 2);
        }
        "Sporoloth Ancient" => {
            let c = t.add(db, A, n, Battlefield);
            t.up();
            t.up();
            t.ctr(c, 2);
            t.act(c);
            t.token("Saproling", 1, 1);
            t.ctr(c, 0);
        }
        "Squeaking Pie Grubfellows" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Raging Goblin", Library);
            t.up();
            t.hands(0, 0);
            assert_eq!(t.amount(B, Graveyard), 1);
        }
        "Stangg, Echo Warrior" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, AX, Battlefield);
            t.equip(a, c);
            t.attack(c);
            let x = t.tokens("Warrior", 1)[0];
            t.pt(x, 5, 4);
            t.tap(x, true);
            assert_eq!(t.all_tokens(A).len(), 2);
            t.end();
            assert_eq!(t.all_tokens(A).len(), 0);
        }
        "Star Athlete" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BAL, Battlefield);
            t.aim = O(a);
            t.yes = false;
            t.attack(c);
            t.life(40, 35);
            t.still(a);
        }
        "Stasis" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.find(A, W);
            t.mana(a);
            t.yes = false;
            t.up();
            t.dead(A, n);
            t.tap(a, true);
        }
        "Stensia Uprising" => {
            let c = t.add(db, A, n, Battlefield);
            t.end();
            t.token("Human", 1, 1);
        }
        "Sticky Fingers" => {
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            t.hit(a);
            t.tokens("Treasure", 1);
            let d = t.add(db, A, SH, Hand);
            t.spell(d, O(a));
            t.hands(1, 0);
        }
        "Sting, Bilbo's Sword" => {
            let a = t.add(db, B, BAL, Battlefield);
            let b = t.add(db, B, V, Battlefield);
            let d = t.add(db, A, BEAR, Battlefield);
            t.aim = O(d);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(c, 2);
            assert_eq!(t.g.obj(c).attached_to, Some(d));
            let e = t.add(db, A, BEAR, Battlefield);
            t.equip(c, e);
            t.pt(e, 4, 2);
        }
        "Storm Fleet Negotiator" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Library);
            let b = t.add(db, B, SH, Library);
            t.attack(c);
            t.tokens("Map", 2);
            t.hands(1, 1);
        }
        "Stormwild Capridor" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, O(c));
            t.ctr(c, 2);
        }
        "Blazing Sunsteel" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Battlefield);
            t.equip(c, a);
            t.pt(a, 5, 4);
            let b = t.add(db, A, SH, Hand);
            t.spell(b, O(a));
            t.life(40, 38);
        }
        "Strata Scythe" => {
            t.prefer = I;
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.amount(A, Exile), 1);
            let a = t.add(db, A, BEAR, Battlefield);
            t.equip(c, a);
            t.pt(a, 7, 7);
        }
        "Strefan, Maurer Progenitor" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, P(B));
            t.end();
            t.tokens("Blood", 1);
            t.next();
            let a = t.add(db, A, SH, Hand);
            t.spell(a, P(A));
            t.end();
            t.tokens("Blood", 2);
            t.next();
            let a = t.add(db, A, "Vampire Nighthawk", Hand);
            t.attack(c);
            t.tokens("Blood", 0);
            let a = t.find(A, "Vampire Nighthawk");
            t.tap(a, true);
            t.has(a, "Indestructible");
        }
        "Subtlety" => {
            let a = t.add(db, A, V, Hand);
            let c = t.add(db, A, n, Hand);
            t.submit(Action::cast(a, vec![]));
            t.cast(c);
            t.check(t.last(a), Library);
        }
        "Suleiman's Legacy" => {
            let a = t.add(db, A, "Aku Djinn", Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(A, "Aku Djinn");
        }
        "Sultai Emissary" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Murder", Hand);
            t.spell(a, O(c));
            assert_eq!(t.lib(A), 29);
            assert!(t.g.is_face_down(*t.g.battlefield.last().unwrap()));
        }
        "Super-Soldier Serum" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, AX, Battlefield);
            let d = t.add(db, A, n, Hand);
            t.spell(d, O(a));
            t.pt(a, 4, 4);
            t.has(a, "Vigilance");
            t.attack(a);
            assert_eq!(t.g.obj(b).attached_to, Some(a));
            t.pt(a, 6, 4);
        }
        "Support Skyforge" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.tokens("Servo", 4);
            t.next();
            t.act(c);
            t.attack(c);
            t.hands(2, 1);
            let x =
                *t.g.player(A)
                    .hand
                    .iter()
                    .find(|&&x| t.name(x) != F)
                    .unwrap();
            assert!(t.g.is_creature(x));
        }
        "Sword of Fire and Ice and War and Peace" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            t.equip(c, a);
            t.pt(a, 6, 6);
            t.hit(a);
            t.hands(1, 0);
            t.life(41, 32);
        }
        "Sword of Sinew and Steel" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, B, AX, Battlefield);
            t.equip(c, a);
            t.aim = O(b);
            t.hit(a);
            t.dead(B, AX);
        }
        "Swordsman's Steel" => {
            let a = t.add(db, A, AX, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.hands(2, 0);
            let b = t.add(db, A, BEAR, Battlefield);
            t.equip(c, b);
            t.pt(b, 6, 6);
        }
        "Blight Herder" => {
            let a = t.add(db, B, V, Exile);
            let b = t.add(db, B, MEM, Exile);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(B, V);
            t.dead(B, MEM);
            t.tokens("Scion", 3);
        }
        "Swordsman, Sharp Scoundrel" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, AX, Battlefield);
            t.aim = O(a);
            let d = t.add(db, A, "A.I.M. Scientists", Hand);
            t.cast(d);
            assert!(t.g.obj(a).attached_to.is_some());
            t.next();
            let x = t.g.obj(a).attached_to.unwrap();
            let z = t.lib(A);
            let y = t.amount(A, Graveyard);
            t.attack(x);
            assert_eq!(t.lib(A), z - 1);
            assert_eq!(t.amount(A, Graveyard), y + 1);
        }
        "Sylvan Shepherd" => {
            let c = t.add(db, A, n, Battlefield);
            t.attack(c);
            let z = t
                .events
                .iter()
                .find_map(|e| {
                    if let Event::DiceRolled { result, .. } = e {
                        Some(*result)
                    } else {
                        None
                    }
                })
                .unwrap();
            t.life(
                40 + match z {
                    1..=9 => 1,
                    10..=19 => 2,
                    20 => 5,
                    _ => panic!(),
                },
                40,
            );
        }
        "Syndicate Recruiter" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.amount(A, Graveyard), 4);
        }
        "Syr Gwyn, Hero of Ashvale" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, AX, Battlefield);
            t.equip(b, a);
            t.attack(a);
            t.hands(1, 0);
            t.life(39, 40);
        }
        "Tainted Observer" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, "Battlegrowth", Hand);
            t.spell(b, O(a));
            let d = t.add(db, A, MEM, Hand);
            t.cast(d);
            t.ctr(a, 2);
        }
        "Tangle Wire" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.phase(B, Step::Upkeep);
            assert_eq!(
                t.g.battlefield
                    .iter()
                    .filter(|&&x| t.g.obj(x).controller == B && t.g.obj(x).tapped)
                    .count(),
                4
            );
        }
        "Teething Wurmlet" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, AX, Hand);
            t.cast(a);
            t.life(41, 40);
            t.ctr(c, 1);
            let a = t.add(db, A, MEM, Hand);
            t.cast(a);
            t.life(42, 40);
            t.ctr(c, 1);
        }
        "Teferi's Puzzle Box" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, V, Hand);
            t.phase(B, Step::Main1);
            t.hands(0, 2);
            t.check(t.last(a), Library);
        }
        "Territorial Witchstalker" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Battlefield);
            let v = t.pow(c);
            t.attack(c);
            assert_eq!(t.pow(c), v + 1);
        }
        "Territory Culler" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Library);
            let b = t.add(db, A, I, Hand);
            t.land(b);
            t.held(A, BEAR);
        }
        "Blind Zealot" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Battlefield);
            let b = t.add(db, B, BAL, Battlefield);
            t.aim = O(b);
            t.hit(c);
            t.dead(A, n);
            t.dead(B, BAL);
        }
        "Thalakos Deceiver" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BAL, Battlefield);
            t.aim = O(a);
            t.hit(c);
            t.dead(A, n);
            assert_eq!(t.g.obj(a).controller, A);
        }
        "Thalia's Lieutenant" => {
            let a = t.add(db, A, V, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(a, 1);
            let a = t.add(db, A, V, Hand);
            t.cast(a);
            t.ctr(c, 1);
        }
        "Thancred Waters" => {
            let a = t.add(db, A, "Isamaru, Hound of Konda", Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.has(a, "Indestructible");
            let d = t.add(db, A, "Unsummon", Hand);
            t.spell(d, O(c));
            assert!(!t.kw(a, "Indestructible"));
        }
        "Thayan Evokers" => {
            let a = t.add(db, A, BEAR, Hand);
            t.prefer = BEAR;
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(A, BEAR);
            t.held(A, "Lightning Bolt");
            t.ctr(c, 1);
        }
        "The Boulder, Ready to Rumble" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Battlefield);
            let a = t.find(A, I);
            t.aim = O(a);
            t.attack(c);
            assert!(t.g.is_creature(a));
            t.ctr(a, 2);
        }
        "The Caretaker" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, MEM, Library);
            let a = t.add(db, A, "Abuna's Chant", Hand);
            t.free(a);
            t.end();
            t.still(t.find(A, MEM));
        }
        "The Celestial Toymaker" => {
            let c = t.add(db, A, n, Battlefield);
            t.attack(c);
            assert_eq!(t.lib(A), 27);
            assert_eq!(t.hand(A) + t.amount(A, Exile), 3);
            t.end();
            assert_eq!(t.hp(B), 40 - t.pow(c) - 2);
        }
        "The Earth King" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.token("Bear", 4, 4);
        }
        "The Eighth Doctor" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.amount(A, Graveyard), 3);
        }
        "The Fantastic Four" => {
            t.count = Some(0);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let z = t.token("Wall", 0, 4);
            t.has(z, "Defender");
            t.next();
            t.count = Some(2);
            t.aim = O(c);
            let a = t.add(db, A, BAL, Hand);
            t.cast(a);
            t.ctr(c, 2);
        }
        "Blood Spatter Analysis" => {
            let a = t.add(db, B, V, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(B, V);
            t.ctr(c, 1);
            assert_eq!(t.lib(A), 29);
        }
        "The Fifteenth Doctor" => {
            let a = t.add(db, A, "Darksteel Ingot", Library);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.held(A, "Darksteel Ingot");
            assert_eq!(t.amount(A, Graveyard), 2);
            t.next();
            let a = t.add(db, A, "Darksteel Ingot", Library);
            t.attack(c);
            assert_eq!(t.count(&t.g.player(A).hand, "Darksteel Ingot"), 2);
            assert_eq!(t.amount(A, Graveyard), 4);
        }
        "The Foretold Soldier" => {
            let c = t.add(db, A, n, Battlefield);
            t.hit(c);
            t.check(t.last(c), Exile);
            t.next();
            assert!(t.can(t.last(c)));
        }
        "The Hourglass Coven" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.armed(A), 3);
            t.hands(0, 0);
        }
        "The Immortal Sun" => {
            let c = t.add(db, A, n, Battlefield);
            t.next();
            t.hands(2, 1);
            let a = t.add(db, A, BEAR, Hand);
            t.cast(a);
            let a = t.find(A, BEAR);
            t.pt(a, 3, 3);
            assert_eq!(t.spell_mana(), 1);
        }
        "The Kenriths' Royal Funeral" => {
            let a = t.add(db, A, "Isamaru, Hound of Konda", Graveyard);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.hands(1, 0);
            t.life(39, 40);
            t.check(t.last(a), Exile);
        }
        "The Lady of Otaria" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Aerial Responder", Library);
            let a = t.add(db, A, "Evolving Wilds", Battlefield);
            t.act(a);
            for _ in 0..4 {
                t.add(db, A, "Aerial Responder", Library);
            }
            t.end();
            t.dead(A, "Evolving Wilds");
            t.held(A, "Aerial Responder");
        }
        "The Madcap Jester" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, MEM, Library);
            t.attack(c);
            t.check(t.last(a), Exile);
            t.phase(A, Step::Main2);
            assert!(t.can(t.last(a)));
        }
        "The Meep" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Battlefield);
            t.attack(c);
            t.dead(A, BAL);
            t.pt(c, 4, 4);
        }
        "The Motherlode, Excavator" => {
            let a = t.add(db, B, "Evolving Wilds", Battlefield);
            let b = t.add(db, B, "Terramorphic Expanse", Battlefield);
            let d = t.add(db, B, "Ancient Tomb", Battlefield);
            let e = t.add(db, B, "Evolving Wilds", Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 4);
            t.next();
            t.aim = O(a);
            t.attack(c);
            t.check(t.last(a), Graveyard);
            assert_eq!(t.g.player(A).counters.values().sum::<i32>(), 0);
        }
        "The Rani" => {
            let a = t.add(db, A, BEAR, Battlefield);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.g.obj(t.all_tokens(A)[0]).attached_to, Some(a));
            assert_eq!(t.pow(a), 4);
            t.next();
            t.aim = O(a);
            t.group(&[a, c]);
            assert_eq!(
                t.all_tokens(A)
                    .iter()
                    .filter(|&&x| t.g.obj(x).attached_to == Some(a))
                    .count(),
                2
            );
            assert_eq!(t.pow(a), 6);
        }
        "Blood Speaker" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Serra Angel", Library);
            let b = t.add(db, A, "Demon of Catastrophes", Library);
            t.up();
            t.dead(A, n);
            t.held(A, "Demon of Catastrophes");
        }
        "The Ruinous Wrecking Crew" => {
            let c = t.add(db, A, n, Hand);
            t.count = Some(1);
            t.cast_x(c, 1);
            let c = t.find(A, n);
            t.ctr(c, 1);
            t.life(40, 38);
        }
        "The Sentry, Golden Guardian" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let z = t.all_tokens(B)[0];
            t.pt(z, 5, 5);
            t.has(z, "Flying");
            t.has(z, "Indestructible");
        }
        "The Spear of Leonidas" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            t.equip(c, a);
            t.count = Some(0);
            t.attack(a);
            t.has(a, "DoubleStrike");
            t.next();
            t.count = Some(1);
            t.attack(a);
            t.token("Horse", 3, 2);
        }
        "The Spirit Oasis" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.hands(1, 0);
        }
        "The Tarrasque" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let a = t.add(db, B, BAL, Battlefield);
            t.attack(c);
            t.dead(B, BAL);
            assert_eq!(t.g.obj(c).damage, 4);
        }
        "The Thing, Ben Grimm" => {
            let c = t.add(db, A, n, Battlefield);
            t.hit(c);
            t.ctr(c, 2);
        }
        "The Thirteenth Doctor" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let a = t.add(db, A, "Think Twice", Graveyard);
            t.aim = O(c);
            t.free(a);
            t.ctr(c, 1);
            t.attack(c);
            t.end();
            t.tap(c, false);
        }
        "The Ur-Dragon" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Library);
            t.attack(c);
            t.still(t.find(A, MEM));
        }
        "Themberchaud" => {
            let a = t.add(db, A, BAL, Battlefield);
            let b = t.add(db, B, DRAKE, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(A, BAL);
            t.still(b);
            t.life(36, 36);
            t.next();
            t.attack(c);
            t.has(c, "Flying");
            t.phase(B, Step::Main1);
            assert!(!t.kw(c, "Flying"));
            t.phase(A, Step::Main1);
            t.tap(c, true);
        }
        "Thendar, the Overminer" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Evolving Wilds", Battlefield);
            t.act(a);
            assert_eq!(t.count(&t.g.battlefield, "Wastes"), 5);
        }
        "Bloodmist Infiltrator" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Battlefield);
            let a = t.add(db, B, BEAR, Battlefield);
            t.attack(c);
            t.dead(A, MEM);
            assert!(!t.blocks(c, a));
        }
        "Third Little Pig" => {
            let c = t.add(db, A, n, Battlefield);
            let v = t.pow(c);
            let a = t.add(db, A, "Jessie Zane, Fangbringer", Hand);
            t.cast(a);
            assert_eq!(t.pow(c), v + 1);
        }
        "Thorin, King of Durin's Folk" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.tokens("Treasure", 1);
            let a = t.add(db, A, "Aerial Responder", Hand);
            t.cast(a);
            t.tokens("Treasure", 2);
        }
        "Thornbite Staff" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Akki Coalflinger", Hand);
            t.cast(a);
            let a = t.find(A, "Akki Coalflinger");
            assert_eq!(t.g.obj(c).attached_to, Some(a));
            let b = t.add(db, A, BEAR, Battlefield);
            t.equip(c, b);
        }
        "Thornscape Battlemage" => {
            let c = t.add(db, A, n, Hand);
            t.kick(c);
            t.life(40, 38);
        }
        "Thought Prison" => {
            let a = t.add(db, B, V, Hand);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.check(t.last(a), Exile);
        }
        "Thousand-Faced Shadow" => {
            let c = t.add(db, A, n, Hand);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, V, Battlefield);
            t.group(&[a, b]);
            t.until(|g| {
                g.legal_actions_of_card(A, c)
                    .iter()
                    .any(|v| matches!(v, Action::Activate { .. }))
            });
            t.act(c);
            assert!(t.all_tokens(A).iter().any(|&x| t.g.obj(x).tapped));
        }
        "Threefold Signal" => {
            let c = t.add(db, A, n, Hand);
            t.submit(Action::cast(c, vec![]));
            t.until(|g| g.pending().purpose() == Some(Purpose::Scry));
            t.until(ready);
            t.still(t.find(A, n));
        }
        "Thunderscape Battlemage" => {
            let a = t.add(db, B, V, Hand);
            let b = t.add(db, B, BAL, Hand);
            let c = t.add(db, A, n, Hand);
            t.kick(c);
            t.hands(0, 0);
            t.dead(B, V);
            t.dead(B, BAL);
        }
        "Tiana, Angelic Mechanic" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Smuggler's Copter", Battlefield);
            t.act(a);
            t.pt(a, 4, 3);
        }
        "Tidal Terror" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, A, BEAR, Battlefield);
            let x = t.add(db, B, BAL, Battlefield);
            t.attack(c);
            t.tap(a, true);
            t.tap(b, true);
            assert!(!t.blocks(c, x));
        }
        "Bloodthirsty Adversary" => {
            let a = t.add(db, A, SH, Graveyard);
            t.count = Some(1);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(c, 1);
            t.check(t.last(a), Exile);
            t.life(40, 38);
        }
        "Timebender" => {
            let c = t.add(db, A, n, Hand);
            let a = t.add(db, A, "Aven Riftwatcher", Hand);
            t.cast(a);
            let b = t.find(A, "Aven Riftwatcher");
            t.ctr(b, 3);
            t.count = Some(0);
            t.aim = O(b);
            t.flip(c);
            t.ctr(b, 1);
        }
        "Tinybones Joins Up" => {
            let a = t.add(db, B, MEM, Hand);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(B, MEM);
            let a = t.add(db, A, "Isamaru, Hound of Konda", Hand);
            t.cast(a);
            assert_eq!(t.lib(B), 29);
            t.life(40, 39);
        }
        "Titan of Littjara" => {
            t.prefer = "Bear";
            let a = t.add(db, A, BEAR, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert!(t.kind(c, "Bear"));
            assert_eq!(t.lib(A), 29);
            assert_eq!(t.amount(A, Graveyard), 1);
            t.next();
            let z = t.lib(A);
            t.attack(c);
            assert_eq!(t.lib(A), z - 1);
            assert_eq!(t.amount(A, Graveyard), 2);
        }
        "Toggo, Goblin Weaponsmith" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, W, Hand);
            t.land(a);
            t.tokens("Equipment", 1);
        }
        "Tolsimir, Friend to Wolves" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.token("Wolf", 3, 3);
            t.life(43, 40);
        }
        "Tomb of Horrors Adventurer" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let a = t.add(db, A, V, Hand);
            t.cast(a);
            assert_eq!(t.count(&t.g.battlefield, V), 2);
        }
        "Tombstone Stairwell" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Graveyard);
            t.phase(B, Step::Upkeep);
            let z = t.token("Zombie", 2, 2);
            t.has(z, "Haste");
            t.phase(B, Step::End);
            t.tokens("Zombie", 0);
        }
        "Tooth Collector" => {
            let a = t.add(db, B, V, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(B, V);
        }
        "Toph, Greatest Earthbender" => {
            let a = t.find(A, F);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let x = t.spell_mana() as i32;
            t.pt(a, x, x);
            t.has(a, "DoubleStrike");
        }
        "Topiary Stomper" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.lib(A), 29);
            t.tap(*t.g.battlefield.last().unwrap(), true);
        }
        "Alora, Rogue Companion" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, B, BAL, Battlefield);
            for (code, land) in [("W", W), ("U", I), ("B", S), ("R", R), ("G", F), ("", "")] {
                let mut h = t.clone();
                if !code.is_empty() {
                    h.add(db, A, land, Hand);
                    h.act(c);
                    h.dead(A, land);
                    h.pt(c, 4, 4);
                    let face = mtgb_sa::specialized(h.name(c)).unwrap();
                    assert_eq!(face.state, format!("Specialize{code}"));
                    assert_eq!(face.base, n);
                    assert!(face.zh.chars().any(|ch| ('一'..='龥').contains(&ch)));
                }
                h.aim = O(a);
                h.attack(a);
                assert!(!h.blocks(a, b));
                h.end();
                h.held(A, BEAR);
                match code {
                    "W" => {
                        h.token("Soldier", 1, 1);
                    }
                    "U" => h.pt(b, 3, 4),
                    "B" => h.life(40, 36),
                    "R" => {
                        h.tokens("Treasure", 1);
                    }
                    "G" => {
                        h.next();
                        h.cast(h.last(a));
                        h.pt(h.find(A, BEAR), 3, 3)
                    }
                    _ => {}
                }
            }
        }
        "Bloodthirsty Conqueror" | "Exquisite Blood" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, P(B));
            t.life(42, 38);
        }
        "Trail of Crumbs" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let z = t.tokens("Food", 1)[0];
            t.act(z);
            t.hands(1, 0);
        }
        "Transcendent Dragon" => {
            let a = t.add(db, A, V, Hand);
            let c = t.add(db, A, n, Hand);
            t.submit(Action::cast(a, vec![]));
            t.cast(c);
            assert!(t.events.iter().any(|v| matches!(
                v,
                Event::ZoneChanged {
                    from_zone: Zone::Stack,
                    to_zone: Exile,
                    ..
                }
            )));
            t.still(t.last(a));
        }
        "Traveler's Cloak" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            t.hands(1, 0);
            assert!(t
                .g
                .card_view(a)
                .keywords
                .iter()
                .any(|k| format!("{k:?}").to_lowercase().contains("walk")));
        }
        "Traveling Plague" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            t.phase(B, Step::Upkeep);
            t.pt(a, 1, 1);
        }
        "Treasure Nabber" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, "Sol Ring", Battlefield);
            t.phase(B, Step::Main1);
            let v =
                t.g.legal_mana_actions(B, &|x| x == a)
                    .into_iter()
                    .next()
                    .unwrap();
            t.run(v);
            assert_eq!(t.g.obj(a).controller, A);
        }
        "Tresserhorn's Lord, Returned" => {
            t.yes = false;
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            t.dead(A, n);
        }
        "Tribute to the World Tree" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Hand);
            t.cast(a);
            let a = t.find(A, BEAR);
            t.pt(a, 4, 4);
            let a = t.add(db, A, BAL, Hand);
            t.cast(a);
            t.hands(1, 0);
        }
        "Triple Triad" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Library);
            let a = t.add(db, B, V, Library);
            let b = t.add(db, B, V, Library);
            t.next();
            assert!(t.can(t.last(a)));
            let z = t.spell_mana();
            t.free(t.last(a));
            t.still(t.find(A, V));
            assert_eq!(t.spell_mana(), z);
        }
        "Turtle Van" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Universal Automaton", Battlefield);
            t.act(c);
            t.attack(c);
            t.ctr(a, 2);
            t.pt(a, 3, 3);
        }
        "Tyrannical Pitlord" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.pt(a, 5, 5);
            t.has(a, "Flying");
            let b = t.add(db, A, "Murder", Hand);
            t.spell(b, O(c));
            t.dead(A, BEAR);
        }
        "Bog Hoodlums" => {
            let a = t.add(db, A, BAL, Library);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(c, 1);
        }
        "U.S.S. Defiant, Mirror Migrant" => {
            let a = t.add(db, A, BEAR, Battlefield);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            assert!(t.g.is_phased_out(a));
            assert!(t.g.is_phased_out(t.last(x)));
        }
        "Ulamog's Nullifier" => {
            let a = t.add(db, B, BEAR, Exile);
            let b = t.add(db, B, MEM, Exile);
            let d = t.add(db, A, V, Hand);
            let c = t.add(db, A, n, Hand);
            t.submit(Action::cast(d, vec![]));
            t.cast(c);
            t.dead(B, BEAR);
            t.dead(B, MEM);
            t.dead(A, V);
        }
        "Ulder Ravengard, Marshal" => {
            let a = t.add(db, A, BEAR, Battlefield);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.attack(a);
            t.held(A, BEAR);
        }
        "Ultron the Annihilator" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.token("Robot", 2, 2);
            t.next();
            t.attack(c);
            t.tokens("Robot", 2);
        }
        "Ultron's Auxiliary" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Battlefield);
            let b = t.add(db, A, SH, Hand);
            t.spell(b, O(a));
            t.ctr(c, 1);
        }
        "Ultron, Unlimited" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Library);
            t.attack(c);
            t.ctr(c, 1);
            t.dead(A, BAL);
            t.token("Robot", 2, 2);
        }
        "Ultros, Obnoxious Octopus" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BAL, Battlefield);
            let d = t.add(db, A, "Concentrate", Hand);
            t.cast(d);
            t.tap(a, true);
            t.ctr(a, 1);
        }
        "Umbris, Fear Manifest" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.amount(B, Exile), 1);
        }
        "Uncover the Moon-Letters" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Divination", Hand);
            t.cast(a);
            t.hands(3, 0);
            assert_eq!(t.lib(A), 25);
        }
        "Unquenchable Fury" => {
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            let d = t.add(db, B, MEM, Hand);
            t.attack(a);
            t.life(40, 39);
            t.phase(A, Step::Main2);
            let d = t.add(db, A, SH, Hand);
            t.spell(d, O(a));
            t.held(A, n);
        }
        "Bogardan Phoenix" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, "Doom Blade", Hand);
            t.spell(x, O(c));
            let z = t.last(c);
            t.ctr(z, 1);
            let a = t.add(db, A, "Doom Blade", Hand);
            t.spell(a, O(z));
            t.check(t.last(c), Exile);
        }
        "Unyielding Gatekeeper" => {
            let c = t.add(db, A, n, Hand);
            let a = t.add(db, A, BEAR, Battlefield);
            t.aim = O(a);
            t.flip(c);
            t.tap(t.last(a), true);
            let c = t.add(db, A, n, Hand);
            let a = t.add(db, B, BEAR, Battlefield);
            t.aim = O(a);
            t.flip(c);
            t.check(t.last(a), Exile);
            let z = t.all_tokens(B);
            assert_eq!(z.len(), 1);
            t.pt(z[0], 2, 2);
        }
        "Uro, Titan of Nature's Wrath" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            t.dead(A, n);
            t.life(43, 40);
            assert_eq!(t.lib(A), 29);
            assert_eq!(t.g.battlefield.len(), 30);
            let c = t.add(db, A, n, Battlefield);
            t.attack(c);
            t.life(46, 40);
            assert_eq!(t.lib(A), 28);
        }
        "Urza's Miter" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, AX, Battlefield);
            let b = t.add(db, A, "Disenchant", Hand);
            t.spell(b, O(a));
            t.hands(1, 0);
        }
        "Uthros Research Craft" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Battlefield);
            t.act(c);
            t.ctr(c, 4);
            let a = t.add(db, A, MEM, Hand);
            t.cast(a);
            t.hands(1, 0);
            t.ctr(c, 5);
        }
        "Valakut Exploration" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Library);
            let b = t.add(db, A, W, Hand);
            t.land(b);
            t.check(t.last(a), Exile);
            assert!(t.can(t.last(a)));
        }
        "Valeron Wardens" => {
            let c = t.add(db, A, n, Battlefield);
            t.hit(c);
            t.ctr(c, 2);
            t.hands(1, 0);
        }
        "Valiant Rescuer" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Street Wraith", Hand);
            t.act(a);
            t.token("Soldier", 1, 1);
        }
        "Valley Floodcaller" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Sage Owl", Battlefield);
            t.attack(a);
            let b = t.add(db, A, SH, Hand);
            t.spell(b, P(B));
            t.tap(a, false);
            t.pt(a, 2, 2);
        }
        "Venomous Brutalizer" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, "Battlegrowth", Hand);
            t.spell(b, O(a));
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(a, 2);
        }
        "Veteran Motorist" => {
            let c = t.add(db, A, n, Hand);
            t.submit(Action::cast(c, vec![]));
            t.until(|g| g.pending().purpose() == Some(Purpose::Scry));
            t.until(ready);
            let c = t.find(A, n);
            let a = t.add(db, A, "Smuggler's Copter", Battlefield);
            t.act(a);
            t.pt(a, 4, 4);
        }
        "Bolg of the North" => {
            let a = t.add(db, A, BAL, Battlefield);
            let b = t.add(db, B, V, Battlefield);
            t.aim = O(b);
            t.prefer = BAL;
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(A, BAL);
            t.dead(B, V);
            t.token("Army", 3, 3);
        }
        "Vexyr, Ich-Tekik's Heir" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Watchwolf", Library);
            let a = t.add(db, A, "Interdisciplinary Studies", Hand);
            t.cast(a);
            let z = t.token("Golem", 3, 3);
            t.has(z, "Vigilance");
        }
        "Veyran, Voice of Duality" => {
            let c = t.add(db, A, n, Battlefield);
            let z = t.pow(c);
            let a = t.add(db, A, SH, Hand);
            t.spell(a, P(B));
            assert_eq!(t.pow(c), z + 2);
        }
        "Vislor Turlough" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            t.still(t.find(B, n));
        }
        "Voidwing Hybrid" => {
            let c = t.add(db, A, n, Graveyard);
            let a = t.add(db, A, "Arcbound Worker", Hand);
            t.cast(a);
            let a = t.add(db, A, "Contentious Plan", Hand);
            t.cast(a);
            t.held(A, n);
        }
        "Volo, Guide to Monsters" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Hand);
            t.cast(a);
            t.token("Bear", 2, 2);
            assert_eq!(t.count(&t.g.battlefield, BEAR), 2);
        }
        "Voracious Hatchling" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(c, 4);
            let a = t.add(db, A, V, Hand);
            t.cast(a);
            t.ctr(c, 3);
            let b = t.add(db, A, ZOMBIE, Hand);
            t.cast(b);
            t.ctr(c, 2);
        }
        "Vulturous Aven" => {
            let a = t.add(db, A, V, Battlefield);
            t.prefer = V;
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(A, V);
            t.hands(2, 0);
            t.life(38, 40);
        }
        "Wagon Wrecker" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, MEM, Hand);
            let z = t.pow(c);
            t.hit(c);
            t.phase(B, Step::Main1);
            t.cast(a);
            t.life(40, 38 - z);
        }
        "Wall of Mourning" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.amount(A, Exile), 1);
        }
        "Wandering Graybeard" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Hill Giant", Library);
            t.up();
            t.life(44, 40);
        }
        "Bone Miser" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Rummaging Goblin", Battlefield);
            let b = t.add(db, A, V, Hand);
            t.act(a);
            t.dead(A, V);
            t.token("Zombie", 2, 2);
        }
        "Warcry Phoenix" => {
            let c = t.add(db, A, n, Graveyard);
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, A, MEM, Battlefield);
            let d = t.add(db, A, BEAR, Battlefield);
            t.group(&[a, b, d]);
            let c = t.find(A, n);
            t.tap(c, true);
            t.phase(A, Step::Main2);
            t.life(40, 35 - t.pow(c));
        }
        "Warden of the Grove" => {
            let c = t.add(db, A, n, Battlefield);
            t.end();
            t.ctr(c, 1);
            t.next();
            let a = t.add(db, A, V, Hand);
            t.cast(a);
            let a = t.find(A, V);
            t.pt(a, 3, 2);
        }
        "Warping Wurm" => {
            let c = t.add(db, A, n, Battlefield);
            t.next();
            t.next();
            t.ctr(c, 1);
        }
        "Warren Torchmaster" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Battlefield);
            let b = t.add(db, A, BEAR, Battlefield);
            t.aim = O(b);
            t.prefer = BAL;
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.has(b, "Haste");
            t.pt(a, 3, 3);
        }
        "Wasp of the Bitter End" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, V, Battlefield);
            t.aim = O(a);
            db.add_custom_card(
                "Name:Probe Bolas\nTypes:Legendary Planeswalker Bolas\nLoyalty:4\nManaCost:2 U B R",
            );
            let a = t.add(db, A, "Probe Bolas", Hand);
            t.cast(a);
            t.dead(A, n);
            t.dead(B, V);
        }
        "Wastescape Battlemage" => {
            let a = t.add(db, B, AX, Battlefield);
            let b = t.add(db, B, V, Battlefield);
            let c = t.add(db, A, n, Hand);
            t.kick(c);
            t.check(t.last(a), Exile);
        }
        "Waystone's Guidance" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Hand);
            t.cast(a);
            t.next();
            let a = t.find(A, BEAR);
            t.attack(a);
            let z = t.token("Warrior", 2, 1);
            t.tap(z, true);
        }
        "Well of Lost Dreams" => {
            let c = t.add(db, A, n, Battlefield);
            t.count = Some(2);
            let a = t.add(db, A, "Revitalize", Hand);
            t.cast(a);
            t.hands(3, 0);
        }
        "Whispering Snitch" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Barrier of Bones", Hand);
            t.cast(a);
            t.life(41, 39);
        }
        "Wickerwing Effigy" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Library);
            t.free(a);
            let a = t.find(A, BAL);
            t.pt(a, 1, 1);
            t.has(a, "Flying");
            assert!(t.kind(a, "Bird"));
        }
        "Bonehoard Dracosaur" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Library);
            t.up();
            assert_eq!(t.amount(A, Exile), 2);
            t.token("Dinosaur", 3, 1);
            t.tokens("Treasure", 1);
        }
        "Wild Pair" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, ZOMBIE, Library);
            let a = t.add(db, A, BEAR, Hand);
            t.cast(a);
            t.still(t.find(A, ZOMBIE));
        }
        "Wildgrowth Walker" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Cenote Scout", Hand);
            t.cast(a);
            t.life(43, 40);
            t.ctr(c, 1);
        }
        "Wilhelt, the Rotcleaver" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, ZOMBIE, Battlefield);
            let b = t.add(db, A, SH, Hand);
            t.spell(b, O(a));
            let z = t.token("Zombie", 2, 2);
            t.has(z, "Decayed");
        }
        "Willbender" => {
            let c = t.add(db, A, n, Hand);
            let z = t.mask(c);
            let a = t.add(db, A, BAL, Battlefield);
            let b = t.add(db, A, BEAR, Battlefield);
            let s = t.add(db, A, G, Hand);
            t.submit(Action::cast(s, vec![O(a)]));
            t.aim = O(b);
            t.act(z);
            t.pt(a, 4, 4);
            t.pt(b, 5, 5);
        }
        "Wingmantle Chaplain" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let z = t.token("Bird", 1, 1);
            t.has(z, "Flying");
        }
        "Winnower Patrol" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Llanowar Elves", Library);
            t.up();
            t.ctr(c, 1);
        }
        "Witch's Cottage" => {
            let a = t.add(db, A, V, Graveyard);
            let c = t.add(db, A, n, Hand);
            t.land(c);
            assert_eq!(t.name(*t.g.player(A).library.last().unwrap()), V);
        }
        "Wolf-Skull Shaman" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Llanowar Elves", Library);
            t.up();
            t.token("Wolf", 2, 2);
        }
        "Wolverine, Claws Out" => {
            let c = t.add(db, A, n, Battlefield);
            t.attack(c);
            t.pt(c, 4, 5);
            t.phase(B, Step::Main1);
            t.pt(c, 2, 5);
        }
        "Worf, Intelligence Contractor" => {
            let a = t.add(db, B, BEAR, Battlefield);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.g.obj(a).controller, A);
            t.has(a, "Haste");
            t.phase(B, Step::Main1);
            assert_eq!(t.g.obj(a).controller, B);
        }
        "Boonweaver Giant" => {
            let a = t.add(db, A, "Holy Strength", Library);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let a = t.find(A, "Holy Strength");
            assert_eq!(t.g.obj(a).attached_to, Some(c));
        }
        "Wormfang Crab" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.amount(A, Exile), 1);
            let a = t.add(db, A, "Murder", Hand);
            t.spell(a, O(c));
            assert_eq!(t.amount(A, Exile), 0);
        }
        "Wormfang Manta" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.phase(B, Step::Main1);
            t.phase(B, Step::End);
            t.phase(B, Step::Main1);
            t.hands(0, 2);
        }
        "Yasova Dragonclaw" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, V, Battlefield);
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            assert_eq!(t.g.obj(a).controller, A);
            t.has(a, "Haste");
            t.phase(B, Step::Main1);
            assert_eq!(t.g.obj(a).controller, B);
        }
        "Yennett, Cryptic Sovereign" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Library);
            t.attack(c);
            t.still(t.find(A, V));
            t.hands(0, 0);
        }
        "Yorion, Sky Nomad" => {
            let a = t.add(db, A, V, Battlefield);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.check(t.last(a), Exile);
            t.end();
            t.still(t.last(a));
        }
        "Yuffie, Materia Hunter" => {
            let a = t.add(db, B, AX, Battlefield);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.g.obj(a).controller, A);
            let b = t.add(db, A, "Murder", Hand);
            t.spell(b, O(c));
            assert_eq!(t.g.obj(a).controller, B);
        }
        "Ziatora's Envoy" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Library);
            t.hit(c);
            t.still(t.find(A, BEAR));
        }
        "Zidane, Tantalus Thief" => {
            let a = t.add(db, B, V, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert_eq!(t.g.obj(a).controller, A);
            t.has(a, "Lifelink");
            t.has(a, "Haste");
            t.phase(B, Step::Main1);
            assert_eq!(t.g.obj(a).controller, B);
            t.tokens("Treasure", 1);
        }
        "Zimone, Infinite Analyst" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Stonecoil Serpent", Hand);
            t.cast_x(a, 1);
            t.ctr(c, 2);
            let b = t.add(db, A, "Stonecoil Serpent", Hand);
            t.cast_x(b, 2);
            t.ctr(c, 2);
        }
        "Zoetic Glyph" => {
            let a = t.add(db, A, AX, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            t.pt(a, 5, 4);
            assert!(t.kind(a, "Golem"));
            let d = t.add(db, A, V, Library);
            let e = t.add(db, A, "Disenchant", Hand);
            t.spell(e, O(t.find(A, n)));
            t.still(t.find(A, V));
        }
        "Bramblearmor Brawler" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Library);
            let a = t.add(db, B, SH, Hand);
            t.phase(B, Step::Main1);
            t.spell(a, P(A));
            t.phase(A, Step::Main1);
            let a = t.find(A, F);
            let a = t.add(db, A, BEAR, Hand);
            t.cast(a);
            let x = t.g.player(A).hand[0];
            t.cast(x);
            t.pt(*t.g.battlefield.last().unwrap(), 3, 3);
        }
        "Éomer, King of Rohan" => {
            let a = t.add(db, A, V, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(c, 1);
            assert_eq!(t.hp(B), 40 - t.pow(c));
            t.phase(B, Step::End);
            t.hands(0, 2);
        }
        "Brazen Dwarf" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Arcane Investigator", Battlefield);
            t.act(a);
            t.life(40, 39);
        }
        "Bright-Palm, Soul Awakener" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, "Battlegrowth", Hand);
            t.spell(b, O(a));
            t.aim = O(a);
            t.attack(c);
            t.ctr(a, 2);
        }
        "Alpharael, Stonechosen" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Battlefield);
            let b = t.add(db, A, SH, Hand);
            t.spell(b, O(a));
            t.attack(c);
            t.life(40, 20);
        }
        "Brilliant Wings" => {
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            t.has(a, "Hexproof");
            let a = t.add(db, A, BEAR, Hand);
            t.cast(a);
            let a = t.find(A, BEAR);
            t.has(a, "Flying");
            t.has(a, "Hexproof");
        }
        "Bringer of the Last Gift" => {
            let a = t.add(db, A, V, Battlefield);
            let b = t.add(db, B, BEAR, Battlefield);
            let d = t.add(db, A, BAL, Graveyard);
            let e = t.add(db, B, MEM, Graveyard);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(A, V);
            t.dead(B, BEAR);
            t.still(t.find(A, BAL));
            t.still(t.find(B, MEM));
        }
        "Broodguard Elite" => {
            let c = t.add(db, A, n, Hand);
            t.cast_x(c, 3);
            let c = t.find(A, n);
            let a = t.add(db, A, BEAR, Battlefield);
            t.aim = O(a);
            let x = t.add(db, A, "Doom Blade", Hand);
            t.spell(x, O(c));
            t.ctr(a, 3);
        }
        "Burning-Rune Demon" => {
            let a = t.add(db, A, V, Library);
            let b = t.add(db, A, BEAR, Library);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.hands(1, 0);
            assert_eq!(t.amount(A, Graveyard), 1);
            assert_eq!(t.lib(A), 30);
        }
        "Bushy Bodyguard" => {
            let a = t.add(db, A, V, Graveyard);
            let b = t.add(db, A, BEAR, Graveyard);
            let d = t.add(db, A, SH, Graveyard);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(c, 2);
            assert_eq!(t.amount(A, Exile), 3);
        }
        "By Elspeth's Command" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Battlefield);
            t.aim = O(a);
            t.count = Some(0);
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.pt(a, 3, 2);
            t.has(a, "Flying");
            t.next();
            t.count = Some(1);
            t.until(|g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.token("Soldier", 1, 1);
        }
        "Cacophony Scamp" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Feral Hydra", Battlefield);
            t.hit(c);
            t.dead(A, n);
            assert!(t.hp(B) < 40 - t.pow(c));
        }
        "Cacophony Unleashed" => {
            let a = t.add(db, A, BAL, Battlefield);
            let b = t.add(db, B, BEAR, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.dead(A, BAL);
            t.dead(B, BEAR);
            t.pt(c, 6, 6);
            t.has(c, "Menace");
        }
        "Calix, Guided by Fate" => {
            let a = t.add(db, A, BEAR, Battlefield);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.pt(a, 3, 3);
        }
        "Call of the Ring" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, V, Battlefield);
            t.up();
            t.hands(1, 1);
            t.life(38, 40);
        }
        "Amphin Mutineer" => {
            let a = t.add(db, A, V, Battlefield);
            t.aim = O(a);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.check(t.last(a), Exile);
            t.token("Salamander", 4, 3);
        }
        "Captain America, Living Legend" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            t.attack(a);
            t.tap(a, false);
            t.phase(A, Step::Main2);
            t.life(40, 38);
        }
        "Captain Howler, Sea Scourge" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Rummaging Goblin", Battlefield);
            let b = t.add(db, A, V, Hand);
            let d = t.add(db, A, BEAR, Battlefield);
            t.aim = O(d);
            t.act(a);
            t.pt(d, 4, 2);
            t.hit(d);
            t.hands(2, 0);
        }
        "Captain Marvel, Apex Avenger" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, "Battlegrowth", Hand);
            t.spell(b, O(a));
            t.ctr(a, 1);
            t.ctr(c, 1);
        }
        "Captain Michael Burnham" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, F, Hand);
            t.land(a);
            t.life(40, 39);
            let a = t.add(db, A, "Rampant Growth", Hand);
            t.cast(a);
            t.life(40, 38);
            t.ctr(c, 1);
        }
        "Captain N'ghathrod" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, MEM, Library);
            t.hit(c);
            assert_eq!(t.lib(B), 28);
            t.dead(B, MEM);
            t.end();
            t.still(t.find(A, MEM));
        }
        "Captured by the Consulate" => {
            let a = t.add(db, B, BAL, Battlefield);
            let b = t.add(db, A, BEAR, Battlefield);
            let d = t.add(db, A, n, Hand);
            t.spell(d, O(a));
            let d = t.add(db, B, G, Hand);
            t.phase(B, Step::Main1);
            t.spell(d, O(b));
            t.pt(a, 7, 7);
            t.pt(b, 2, 2);
        }
        "Carnage, Crimson Chaos" => {
            let a = t.add(db, A, V, Graveyard);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.still(t.find(A, V));
        }
        "Carpet of Flowers" => {
            let c = t.add(db, A, n, Battlefield);
            t.next();
            assert_eq!(t.g.player(A).pool.total(), 1);
        }
        "Cat Collector" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let z = t.tokens("Food", 1)[0];
            t.act(z);
            t.token("Cat", 1, 1);
        }
        "Cemetery Desecrator" => {
            let a = t.add(db, A, BAL, Graveyard);
            let b = t.add(db, B, V, Battlefield);
            t.count = Some(1);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.check(t.last(a), Exile);
            t.dead(B, V);
        }
        _ => panic!("missing trigger scenario {n}"),
    }
}

// Additional continuous-effect and blocking contexts used by the catalog suites.
#[allow(unused_variables)]
pub(crate) fn supplement(db: &mut mtg_engine::CardDb, n: &str) {
    use mtg_engine::{card::CounterKind, DevOp};
    let top = [F, I, R, W, S].repeat(6);
    let a = [F, W, I, R, S, "Wastes"].repeat(4);
    let spec = json!({"name":"mechanic","start":{"turn":5,"active":0,"phase":"main1"},"players":[{"life":40,"library":top,"battlefield":a},{"life":40,"library":top,"battlefield":[F,R,W,I,S]}]});

    let mut t = Test {
        g: scenario::build(db, &serde_json::from_value(spec).unwrap()).unwrap(),
        events: vec![],
        aim: P(B),
        prefer: "",
        all: false,
        yes: true,
        count: None,
    };
    match n {
        "Balthor the Defiled" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Changeling Outcast", Battlefield);
            let a = t.add(db, B, "Changeling Outcast", Battlefield);
            t.pt(a, 2, 2);
            t.pt(c, 2, 2);
        }
        "Thrull Champion" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Changeling Outcast", Battlefield);
            t.pt(a, 2, 2);
            t.pt(c, 3, 3);
        }
        "Myr Galvanizer" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Myr Galvanizer", Battlefield);
            t.pt(a, 3, 3);
            t.pt(c, 3, 3);
        }
        "Tolsimir Wolfblood" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Watchwolf", Battlefield);
            t.pt(a, 5, 5);
            t.pt(c, 3, 4);
        }
        "Angrath, Captain of Chaos" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, B, BEAR, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.has(a, "Menace");
            assert!(!t.kw(b, "Menace"));
        }
        "Kindred Boon" => {
            let a = t.add(db, A, BEAR, Battlefield);
            t.prefer = "Bear";
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert!(!t.kw(a, "Indestructible"));
            t.act(c);
            t.has(a, "Indestructible");
        }
        "Nahiri, Storm of Stone" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.has(a, "FirstStrike");
            t.phase(B, Step::Main1);
            assert!(!t.kw(a, "FirstStrike"));
        }
        "Purphoros, Bronze-Blooded" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let c = t.add(db, A, n, Battlefield);
            assert!(!t.g.is_creature(c));
            t.has(a, "Haste");
            for _ in 0..4 {
                t.add(db, A, "Raging Goblin", Battlefield);
            }
            assert!(t.g.is_creature(c));
        }
        "Zur, Eternal Schemer" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Fear of Ridicule", Battlefield);
            t.has(a, "Deathtouch");
            t.has(a, "Hexproof");
            t.has(a, "Lifelink");
        }
        "Tezzeret, Master of the Bridge" => {
            let a = t.add(db, A, AX, Battlefield);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let v = t.spell_mana();
            let a = t.add(db, A, BEAR, Hand);
            t.cast(a);
            assert_eq!(t.spell_mana(), v + 1);
        }
        "Arixmethes, Slumbering Isle" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            assert!(!t.g.is_creature(c));
            t.ctr(c, 5);
            let a = t.add(db, A, BEAR, Hand);
            t.cast(a);
            t.ctr(c, 4);
        }
        "Colossus of Akros" => {
            let c = t.add(db, A, n, Battlefield);
            assert!(!t.kw(c, "Trample"));
            t.act(c);
            t.has(c, "Trample");
            t.pt(c, 20, 20);
        }
        "Death-Mask Duplicant" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, DRAKE, Graveyard);
            assert!(!t.kw(c, "Flying"));
            t.act(c);
            t.has(c, "Flying");
            t.check(t.last(a), Exile);
        }
        "Duggan, Private Detective" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BAL, Hand);
            assert_eq!(t.pow(c), 1);
            let b = t.add(db, A, "Serra Angel", Hand);
            assert_eq!(t.pow(c), 2);
        }
        "Futurist Operative" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BEAR, Battlefield);
            assert!(t.g.can_block(a, c));
            t.attack(c);
            t.pt(c, 1, 1);
            assert!(!t.g.can_block(a, c));
        }
        "Kelsien, the Plague" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, V, Battlefield);
            t.act(c);
            t.dead(B, V);
            t.pt(c, 3, 3);
        }
        "Mistform Wall" => {
            let c = t.add(db, A, n, Battlefield);
            t.has(c, "Defender");
            t.prefer = "Bear";
            t.act(c);
            assert!(!t.kw(c, "Defender"));
        }
        "Myojin of Cleansing Fire"
        | "Myojin of Infinite Rage"
        | "Myojin of Life's Web"
        | "Myojin of Night's Reach"
        | "Myojin of Seeing Winds" => {
            let c = t.add(db, A, n, Battlefield);
            assert!(!t.kw(c, "Indestructible"));
            t.g.dev(DevOp::Counters {
                card: c,
                kind: CounterKind::Named("DIVINITY".into()),
                delta: 1,
            })
            .unwrap();
            t.has(c, "Indestructible");
        }
        "Pharika, God of Affliction" => {
            let c = t.add(db, A, n, Battlefield);
            assert!(!t.g.is_creature(c));
            for _ in 0..5 {
                t.add(db, A, ZOMBIE, Battlefield);
            }
            assert!(t.g.is_creature(c));
        }
        "Sigardian Paladin" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            assert!(!t.kw(c, "Trample"));
            let b = t.add(db, A, "Battlegrowth", Hand);
            t.spell(b, O(a));
            t.has(c, "Trample");
            t.has(c, "Lifelink");
            t.phase(B, Step::Main1);
            assert!(!t.kw(c, "Trample"));
        }
        "War Balloon" => {
            let c = t.add(db, A, n, Battlefield);
            assert!(!t.g.is_creature(c));
            t.g.dev(DevOp::Counters {
                card: c,
                kind: CounterKind::Named("FIRE".into()),
                delta: 3,
            })
            .unwrap();
            assert!(t.g.is_creature(c));
        }
        "Warden of the Inner Sky" => {
            let c = t.add(db, A, n, Battlefield);
            assert!(!t.kw(c, "Flying"));
            t.g.dev(DevOp::Counters {
                card: c,
                kind: CounterKind::P1P1,
                delta: 3,
            })
            .unwrap();
            t.has(c, "Flying");
            t.has(c, "Vigilance");
        }
        "Winter Soldier, Icy Assassin" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, AX, Battlefield);
            t.pt(c, 2, 2);
            t.equip(a, c);
            t.pt(c, 6, 2);
        }
        "Jasmine Boreal of the Seven" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let a = t.add(db, B, "Wind Drake", Battlefield);
            let b = t.add(db, B, BEAR, Battlefield);
            assert!(!t.g.can_block(a, t.find(A, BEAR)));
            assert!(t.g.can_block(b, t.find(A, BEAR)));
        }
        "Kithkin Armor" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let a = t.add(db, B, BAL, Battlefield);
            let b = t.add(db, B, BEAR, Battlefield);
            let z = t.find(A, BEAR);
            let c = t.add(db, A, n, Hand);
            t.spell(c, O(z));
            assert!(!t.g.can_block(a, z));
            assert!(t.g.can_block(b, z));
        }
        "Technodrome" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BEAR, Battlefield);
            assert!(!t.g.can_block(c, a));
            let b = t.add(db, A, G, Hand);
            t.spell(b, O(c));
            assert!(t.g.can_block(c, a));
        }
        "Genju of the Fens" => {
            let a = t.find(A, S);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            let c = t.find(A, n);
            assert_eq!(t.g.obj(c).attached_to, Some(a));
            t.g.dev(DevOp::Move {
                card: a,
                zone: Exile,
                bottom: false,
            })
            .unwrap();
            t.until(ready);
            t.dead(A, n);
        }
        "Puppet Crafting" => {
            let a = t.add(db, A, AX, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            let c = t.find(A, n);
            assert_eq!(t.g.obj(c).attached_to, Some(a));
            t.pt(a, 5, 5);
        }
        "Asinine Antics" | "Breaking Wave" | "Saproling Symbiosis" => {
            let c = t.add(db, A, n, Hand);
            let a = t.add(db, B, BEAR, Battlefield);
            t.phase(A, Step::BeginCombat);
            assert!(t.can(c));
            t.free(c);
            assert_eq!(t.spell_mana(), 6);
        }
        "Ghitu Fire" => {
            let c = t.add(db, A, n, Hand);
            let a = t.add(db, B, BEAR, Battlefield);
            t.phase(A, Step::BeginCombat);
            assert!(t.can(c));
            t.free(c);
            assert!(t.spell_mana() >= 3);
        }
        "Silver Scrutiny" => {
            let c = t.add(db, A, n, Hand);
            t.phase(A, Step::BeginCombat);
            let mut v = Action::cast(c, vec![]);
            if let Action::Cast { choices, .. } = &mut v {
                choices.x = 4;
            };
            assert!(t.g.check_action(A, &v).is_err());
            t.cast_x(c, 3);
            t.hands(3, 0);
        }
        "Twilight's Call" => {
            let c = t.add(db, A, n, Hand);
            let a = t.add(db, B, BEAR, Battlefield);
            t.phase(A, Step::BeginCombat);
            assert!(t.can(c));
            t.free(c);
            assert_eq!(t.spell_mana(), 8);
        }
        "Harbinger of the Tides" => {
            let c = t.add(db, A, n, Hand);
            let a = t.add(db, B, BEAR, Battlefield);
            t.phase(A, Step::BeginCombat);
            assert!(t.can(c));
            t.free(c);
            assert_eq!(t.spell_mana(), 4);
        }
        "Mystical Tether" => {
            let c = t.add(db, A, n, Hand);
            let a = t.add(db, B, BEAR, Battlefield);
            t.phase(A, Step::BeginCombat);
            assert!(t.can(c));
            t.free(c);
            assert_eq!(t.spell_mana(), 5);
        }
        "Molten Exhale" => {
            let c = t.add(db, A, n, Hand);
            let a = t.add(db, B, BEAR, Battlefield);
            t.phase(A, Step::BeginCombat);
            assert!(!t.can(c));
            let a = t.add(db, A, "Shivan Dragon", Battlefield);
            assert!(t.can(c));
            t.free(c);
            assert_eq!(t.spell_mana(), 2);
            t.dead(B, BEAR);
        }
        "Tegwyll's Scouring" => {
            let c = t.add(db, A, n, Hand);
            for _ in 0..2 {
                t.add(db, A, DRAKE, Battlefield);
            }
            t.phase(A, Step::BeginCombat);
            assert!(!t.can(c));
            let a = t.add(db, A, DRAKE, Battlefield);
            assert!(t.can(c));
            t.free(c);
            assert_eq!(t.amount(A, Graveyard), 4);
        }
        "Viral Spawning" => {
            let c = t.add(db, A, n, Graveyard);
            assert!(!t.can(c));
            t.g.dev(DevOp::PlayerCounters {
                player: B,
                kind: CounterKind::Named("POISON".into()),
                delta: 3,
            })
            .unwrap();
            assert!(t.can(c));
            t.free(c);
            t.check(t.last(c), Exile);
            t.token("Beast", 3, 3);
        }
        "Anikthea, Hand of Erebos" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Fear of Ridicule", Battlefield);
            t.has(a, "Menace");
        }
        "Artillery Enthusiast" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            assert!(!t.kw(a, "Menace"));
            let b = t.add(db, A, "Holy Strength", Hand);
            t.spell(b, O(a));
            t.has(a, "Menace");
        }
        "Don Andres, the Renegade" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BEAR, Battlefield);
            let b = t.add(db, A, "Control Magic", Hand);
            t.spell(b, O(a));
            t.pt(a, 4, 4);
            t.has(a, "Menace");
            t.has(a, "Deathtouch");
            assert!(t.kind(a, "Pirate"));
        }
        "Fear of Ridicule" => {
            let c = t.add(db, A, n, Battlefield);
            t.has(c, "Menace");
        }
        "Frost Fair Lure Fish" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Changeling Outcast", Battlefield);
            let a = t.add(db, B, V, Battlefield);
            let b = t.add(db, B, BAL, Battlefield);
            assert!(!t.g.can_block(a, c));
            assert!(t.g.can_block(b, c));
        }
        "Herigast, Erupting Nullkite" => {
            let a = t.add(db, A, BAL, Battlefield);
            let b = t.add(db, A, BEAR, Hand);
            let v = t.legal(b).len();
            let c = t.add(db, A, n, Battlefield);
            assert!(t.legal(b).len() > v);
        }
        "Lo and Li, Twin Tutors" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Changeling Outcast", Battlefield);
            t.has(a, "Lifelink");
        }
        "Mikaeus, the Unhallowed" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, V, Battlefield);
            t.pt(a, 3, 3);
            t.pt(b, 2, 1);
            t.has(a, "Undying");
        }
        "Roshan, Hidden Magister" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Willbender", Hand);
            let z = t.mask(a);
            t.has(z, "Menace");
        }
        "Skrelv's Hive" => {
            let c = t.add(db, A, n, Battlefield);
            t.up();
            let z = t.token("Mite", 1, 1);
            assert!(!t.kw(z, "Lifelink"));
            t.g.dev(DevOp::PlayerCounters {
                player: B,
                kind: CounterKind::Named("POISON".into()),
                delta: 3,
            })
            .unwrap();
            t.has(z, "Lifelink");
        }
        "Forsaken Monument" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Battlefield);
            let b = t.add(db, A, BEAR, Battlefield);
            t.pt(a, 3, 3);
            t.pt(b, 2, 2);
        }
        "Gauntlet of Power" => {
            t.prefer = "Red";
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let a = t.add(db, A, "Raging Goblin", Battlefield);
            let b = t.add(db, B, "Raging Goblin", Battlefield);
            t.pt(a, 2, 2);
            t.pt(b, 2, 2);
        }
        "Intrepid Adversary" => {
            let a = t.add(db, A, BEAR, Battlefield);
            t.count = Some(1);
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(c, 1);
            t.pt(a, 3, 3);
        }
        "Righteous Valkyrie" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let z = t.g.starting_life(A);
            t.g.dev(DevOp::Life {
                player: A,
                life: z + 6,
            })
            .unwrap();
            t.pt(a, 2, 2);
            t.g.dev(DevOp::Life {
                player: A,
                life: z + 7,
            })
            .unwrap();
            t.pt(a, 4, 4);
        }
        "Ruxa, Patient Professor" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, DRAKE, Battlefield);
            t.pt(a, 3, 3);
            t.pt(b, 2, 2);
        }
        "Soulcatchers' Aerie" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Sage Owl", Battlefield);
            let b = t.add(db, A, "Sage Owl", Battlefield);
            let b = t.add(db, A, SH, Hand);
            t.spell(b, O(a));
            t.ctr(c, 1);
            t.pt(t.find(A, "Sage Owl"), 2, 2);
        }
        "Djeru and Hazoret" => {
            let c = t.add(db, A, n, Battlefield);
            t.has(c, "Haste");
            t.has(c, "Vigilance");
            let a = t.add(db, A, V, Hand);
            let b = t.add(db, A, V, Hand);
            assert!(!t.kw(c, "Haste"));
        }
        "Ephara, God of the Polis"
        | "Karametra, God of Harvests"
        | "Klothys, God of Destiny"
        | "Mogis, God of Slaughter" => {
            let c = t.add(db, A, n, Battlefield);
            assert!(!t.g.is_creature(c));
            for _ in 0..7 {
                t.add(db, A, "Watchwolf", Battlefield);
                t.add(db, A, "Walking Corpse", Battlefield);
                t.add(db, A, "Wind Drake", Battlefield);
                t.add(db, A, "Raging Goblin", Battlefield);
            }
            assert!(t.g.is_creature(c));
        }
        "Evolving Adaptive" | "Exuberant Fuseling" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let z = t.pow(c);
            t.g.dev(DevOp::Counters {
                card: c,
                kind: CounterKind::Named("OIL".into()),
                delta: 1,
            })
            .unwrap();
            assert_eq!(t.pow(c), z + 1);
        }
        "Gunner Conscript" => {
            let c = t.add(db, A, n, Battlefield);
            let z = t.pow(c);
            let a = t.add(db, A, "Holy Strength", Hand);
            t.spell(a, O(c));
            assert_eq!(t.pow(c), z + 2);
        }
        "Krang, Master Mind" => {
            let c = t.add(db, A, n, Battlefield);
            let z = t.pow(c);
            let a = t.add(db, A, MEM, Battlefield);
            assert_eq!(t.pow(c), z + 1);
        }
        "Repentant Vampire" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, ZOMBIE, Battlefield);
            assert!(t.legal(c).is_empty());
            for _ in 0..7 {
                t.add(db, A, F, Graveyard);
            }
            assert!(!t.legal(c).is_empty());
        }
        "Roc Hatchling" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.ctr(c, 4);
            t.g.dev(DevOp::Counters {
                card: c,
                kind: CounterKind::Named("SHELL".into()),
                delta: -4,
            })
            .unwrap();
            t.has(c, "Flying");
        }
        "Shoreline Scout" => {
            let c = t.add(db, A, n, Battlefield);
            let z = t.pow(c);
            let a = t.add(db, A, I, Hand);
            t.land(a);
            assert_eq!(t.pow(c), z + 1);
        }
        "Teething Wurmlet" => {
            let c = t.add(db, A, n, Battlefield);
            assert!(!t.kw(c, "Deathtouch"));
            for _ in 0..3 {
                t.add(db, A, MEM, Battlefield);
            }
            t.has(c, "Deathtouch");
        }
        "The Tarrasque" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            t.has(c, "Haste");
        }
        "Umbris, Fear Manifest" => {
            let c = t.add(db, A, n, Battlefield);
            let z = t.pow(c);
            let a = t.add(db, B, F, Exile);
            assert_eq!(t.pow(c), z + 1);
        }
        "Uthros Research Craft" => {
            let c = t.add(db, A, n, Battlefield);
            assert!(!t.g.is_creature(c));
            t.g.dev(DevOp::Counters {
                card: c,
                kind: CounterKind::Named("CHARGE".into()),
                delta: 12,
            })
            .unwrap();
            assert!(t.g.is_creature(c));
            t.has(c, "Flying");
        }
        "Gríma, Saruman's Footman" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BEAR, Battlefield);
            assert!(!t.g.can_block(a, c));
        }
        "Topiary Stomper" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, B, BEAR, Battlefield);
            assert!(t.g.can_block(c, a));
            let lands = t.g.battlefield.clone();
            for &x in &lands[..18] {
                t.g.dev(DevOp::Remove { card: x }).unwrap();
            }
            assert!(!t.g.can_block(c, a));
        }
        "Brilliant Wings" | "Rune of Flight" | "Rune of Might" | "Rune of Mortality"
        | "Rune of Speed" | "Rune of Sustenance" => {
            let a = t.add(db, A, BEAR, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            let c = t.find(A, n);
            assert_eq!(t.g.obj(c).attached_to, Some(a));
            t.g.dev(DevOp::Move {
                card: a,
                zone: Exile,
                bottom: false,
            })
            .unwrap();
            t.until(ready);
            t.dead(A, n);
        }
        "Captured by the Consulate" | "Psychic Overload" => {
            let a = t.add(db, B, BEAR, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            let c = t.find(A, n);
            assert_eq!(t.g.obj(c).attached_to, Some(a));
            t.g.dev(DevOp::Move {
                card: a,
                zone: Exile,
                bottom: false,
            })
            .unwrap();
            t.until(ready);
            t.dead(A, n);
        }
        "Mechanized Production" | "Relic Ward" | "Zoetic Glyph" => {
            let a = t.add(db, A, AX, Battlefield);
            let b = t.add(db, A, n, Hand);
            t.spell(b, O(a));
            let c = t.find(A, n);
            assert_eq!(t.g.obj(c).attached_to, Some(a));
            t.g.dev(DevOp::Move {
                card: a,
                zone: Exile,
                bottom: false,
            })
            .unwrap();
            t.until(ready);
            t.dead(A, n);
        }
        "Arcbound Fiend" => {
            let x = t.add(db, A, n, Hand);
            t.cast(x);
            let c = t.find(A, n);
            let a = t.add(db, B, MEM, Battlefield);
            let b = t.add(db, B, ZOMBIE, Battlefield);
            let d = t.add(db, B, BEAR, Battlefield);
            assert!(t.g.can_block(a, c) && t.g.can_block(b, c) && !t.g.can_block(d, c));
        }
        _ => panic!("unhandled continuous fixture {n}"),
    }
}
