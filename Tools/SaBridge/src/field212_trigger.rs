//! Real cast, upkeep, combat, trigger and delayed resolution scenarios for batch 212.
use super::*;
use mtg_engine::{card::CardType, decision::Opt, mana::Color, scenario, Event, Zone};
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
const C: PlayerId = PlayerId(2);
const D: PlayerId = PlayerId(3);
fn ready(g: &Game) -> bool {
    matches!(g.pending(), Decision::Priority { .. })
        && g.stack.is_empty()
        && g.cast_window().is_none()
}
impl Test {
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
                    options, min, max, ..
                } if options.iter().all(|o| matches!(o, Opt::Mode(_))) && self.count.is_some() => {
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
    fn zone(&self, id: ObjectId, z: Zone) -> ObjectId {
        let x = self
            .g
            .obj(id)
            .moved_to
            .unwrap_or_else(|| panic!("{} did not move to {z:?}", self.name(id)));
        assert_eq!(self.g.obj(x).zone, z);
        x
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
    let mut spec = json!({"name":"mechanic","start":{"turn":5,"active":0,"phase":"main1"},"players":[{"life":if n=="Cosmos Elixir"{20}else{40},"library":top,"battlefield":a},{"life":40,"library":top,"battlefield":[F,R,W,I,S]}]});
    if matches!(
        n,
        "Canal Courier" | "Nelly Borca, Impulsive Accuser" | "Super State"
    ) {
        let v = spec["players"][1].clone();
        let players = spec["players"].as_array_mut().unwrap();
        players.extend([v.clone(), v]);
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
        "Caldera Breaker"
            | "Corpseweaver Prodigy"
            | "Bone Rattler"
            | "Prototype X-8"
            | "Seatower Imprisonment"
            | "Foundry Groundbreaker"
            | "Legion Reconsecrator"
            | "Sigardian Evangel"
    ) {
        let helpers = [
            "Reassembling Skeleton",
            "Mishra's Foundry",
            "Volcanic Geyser",
            "Bridge from Below",
            "Soldiers of the Watch",
            BEAR,
            BAL,
        ];
        if n == "Corpseweaver Prodigy" {
            db.get("Bridge from Below").unwrap();
        }
        let v: Vec<_> = helpers.iter().filter_map(|n| db.script_text(n)).collect();
        t.g.set_card_library(std::sync::Arc::new(mtg_engine::db::CardLibrary::new({ let mut lib=mtg_engine::CardDb::from_texts(v.iter().map(String::as_str));lib.add_token_script("b_2_2_zombie","Name:Zombie Token\nManaCost:no cost\nColors:black\nTypes:Creature Zombie\nPT:2/2\nOracle:\n");lib })));
    }
    match n {
        "Academy Loremaster" => {
            for draw in [true, false] {
                let mut t = t.clone();
                t.yes = draw;
                let c = t.add(db, A, n, Battlefield);
                t.phase(B, Step::Main1);
                t.hands(0, if draw { 2 } else { 1 });
                let x = t.add(db, B, "Hill Giant", Hand);
                assert_eq!(t.can(x), !draw);
            }
        }
        "Academy Researchers" => {
            let a = t.add(db, A, "Holy Strength", Hand);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let aura = t.find(A, "Holy Strength");
            assert_eq!(t.g.obj(aura).attached_to, Some(c));
            t.pt(c, 3, 4);
        }
        "Aerial Surveyor" => {
            for more in [true, false] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                let x = t.add(db, A, BEAR, Battlefield);
                if more {
                    for _ in 0..20 {
                        t.add(db, B, I, Battlefield);
                    }
                }
                t.act(c);
                t.tap(x, true);
                t.attack(c);
                assert_eq!(t.lib(A), if more { 29 } else { 30 });
            }
        }
        "Agent Frank Horrigan" => {
            let x = t.add(db, A, "Hangarback Walker", Hand);
            t.cast_x(x, 1);
            let x = t.find(A, "Hangarback Walker");
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.ctr(x, 3);
            t.next();
            t.attack(c);
            t.ctr(x, 5);
            t.has(c, "Indestructible");
        }
        "Akuta, Born of Ash" => {
            for extra in [true, false] {
                let mut t = t.clone();
                let z = t.add(db, A, n, Graveyard);
                if extra {
                    t.add(db, A, I, Hand);
                    t.add(db, A, F, Hand);
                }
                t.up();
                if extra {
                    t.zone(z, Battlefield);
                    t.dead(A, S);
                } else {
                    t.check(z, Graveyard);
                }
            }
        }
        "Alexios, Deimos of Kosmos" => {
            let c = t.add(db, A, n, Battlefield);
            t.phase(B, Step::Upkeep);
            t.ctr(c, 1);
            assert_eq!(t.g.obj(c).controller, B);
            t.has(c, "Haste");
            t.up();
            t.ctr(c, 2);
            assert_eq!(t.g.obj(c).controller, A);
            t.tap(c, false);
        }
        "Ambitious Augmenter" => {
            let c = t.add(db, A, n, Battlefield);
            let z = t.add(db, A, BEAR, Hand);
            t.cast(z);
            t.ctr(c, 1);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            t.token("Fractal", 2, 2);
        }
        "Amzu, Swarm's Hunger" => {
            let c = t.add(db, A, n, Battlefield);
            for card in [BEAR, BAL] {
                let z = t.add(db, A, card, Graveyard);
                let l = t.add(db, A, "Raise Dead", Hand);
                t.spell(l, O(z));
                let v = t.token("Insect", 3, 3);
                t.has(v, "Menace");
            }
        }
        "Ana Battlemage" => {
            for k in [vec![0], vec![1], vec![0, 1]] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Hand);
                let y = t.add(db, B, DRAKE, Battlefield);
                for _ in 0..3 {
                    t.add(db, B, I, Hand);
                }
                let mut a = Action::cast(c, vec![]);
                if let Action::Cast { choices, .. } = &mut a {
                    choices.kicked = k.contains(&0);
                    if k.contains(&1) {
                        choices.optional_costs = vec![0];
                    }
                }
                t.run(a);
                let l = k.contains(&0);
                let r = k.contains(&1);
                if n == "Ana Battlemage" {
                    t.hands(0, if l { 0 } else { 3 });
                    t.tap(y, r);
                    t.life(40, if r { 38 } else { 40 });
                } else if n == "Stormscape Battlemage" {
                    t.life(if l { 43 } else { 40 }, 40);
                    if r {
                        t.zone(y, Graveyard);
                    } else {
                        t.still(y)
                    }
                } else {
                    if l {
                        t.zone(y, Graveyard);
                    } else {
                        t.still(y)
                    }
                    t.hands(if r { 2 } else { 0 }, 3);
                }
            }
        }
        "Anax, Hardened in the Forge" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, "Mons's Goblin Raiders", Battlefield);
            t.pt(c, 3, 3);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.token("Satyr", 1, 1);
            let x = t.add(db, A, BAL, Battlefield);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.tokens("Satyr", 3);
        }
        "Ancient Brass Dragon" => {
            let c = t.add(db, A, n, Battlefield);
            let v = t.add(db, B, V, Graveyard);
            t.hit(c);
            let x = t.zone(v, Battlefield);
            assert_eq!(t.g.obj(x).controller, A);
        }
        "Anowon, the Ruin Thief" => {
            for card in [BEAR, I] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                t.add(db, B, card, Library);
                t.hit(c);
                assert_eq!(t.lib(B), 29);
                t.hands(usize::from(card == BEAR), 0);
            }
        }
        "Anrakyr the Traveller" => {
            for gy in [true, false] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                if gy {
                    t.add(db, A, AX, Graveyard);
                } else {
                    t.add(db, A, AX, Hand);
                }
                t.attack(c);
                t.find(A, AX);
                t.life(39, 40);
            }
        }
        "Anthropological Mission" => {
            let c = t.add(db, A, n, Battlefield);
            for j in 1..=3 {
                let sh = t.add(db, A, SH, Hand);
                t.spell(sh, P(B));
                t.ctr(c, j);
                assert_eq!(t.hand(A), usize::from(j == 3));
            }
        }
        "Aragorn, King of Gondor" => {
            let y = t.add(db, B, BAL, Battlefield);
            let v = t.add(db, B, BEAR, Battlefield);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.end();
            t.hands(1, 0);
            t.next();
            t.attack(c);
            t.tap(c, false);
            assert!(!t.blocks(c, y));
            t.phase(A, Step::Main2);
            t.life(44, 36);
        }
        "Archaeomancer's Map" => {
            for more in [true, false] {
                let mut t = t.clone();
                if more {
                    for _ in 0..19 {
                        t.add(db, B, I, Battlefield);
                    }
                }
                let entry = t.add(db, A, n, Hand);
                t.cast(entry);
                let c = t.find(A, n);
                t.hands(2, 0);
                assert_eq!(t.count(&t.g.player(A).hand, W), 2);
                t.phase(B, Step::Main1);
                let x = t.add(db, B, F, Hand);
                t.land(x);
                t.hands(if more { 1 } else { 2 }, 1);
            }
        }
        "Archghoul of Thraben" => {
            for card in [ZOMBIE, I] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                let v = t.add(db, A, card, Library);
                let x = t.add(db, A, ZOMBIE, Battlefield);
                let k = t.add(db, A, "Murder", Hand);
                t.spell(k, O(x));
                t.zone(v, if card == I { Graveyard } else { Hand });
            }
        }
        "Arming Gala" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let z = t.add(db, A, BAL, Hand);
            let y = t.add(db, A, V, Library);
            let w = t.add(db, A, MEM, Graveyard);
            let c = t.add(db, A, n, Battlefield);
            t.end();
            t.pt(x, 3, 3);
            for (v, p) in [(z, 5), (y, 3), (w, 2)] {
                assert_eq!(t.pow(v), p);
            }
        }
        "Armory Automaton" => {
            let x = t.add(db, A, AX, Battlefield);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            assert_eq!(t.g.obj(x).attached_to, Some(c));
            t.next();
            let y = t.add(db, A, AX, Battlefield);
            t.aim = O(y);
            t.attack(c);
            assert_eq!(t.g.obj(y).attached_to, Some(c));
        }
        "Arna Kennerüd, Skycaptain" => {
            let z = t.add(db, A, "Hangarback Walker", Hand);
            t.cast_x(z, 1);
            let x = t.find(A, "Hangarback Walker");
            let e = t.add(db, A, AX, Battlefield);
            t.equip(e, x);
            let c = t.add(db, A, n, Battlefield);
            t.next();
            t.attack(x);
            t.ctr(x, 2);
            t.pt(x, 6, 2);
        }
        "As Foretold" => {
            let c = t.add(db, A, n, Battlefield);
            t.up();
            t.ctr(c, 1);
            t.phase(A, Step::Main1);
            let x = t.add(db, A, V, Hand);
            let y = t.add(db, A, V, Hand);
            assert!(t.legal(x).len() > 1);
            let a = t
                .legal(x)
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..}if choices.alt.is_some()))
                .unwrap();
            t.run(a);
            assert_eq!(t.legal(y).len(), 1);
        }
        "Ashes of the Abhorrent" => {
            let z = t.add(db, A, "Reassembling Skeleton", Graveyard);
            assert!(!t.legal(z).is_empty());
            let c = t.add(db, A, n, Battlefield);
            assert!(t.legal(z).is_empty());
            let x = t.add(db, A, BEAR, Battlefield);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.life(41, 40);
        }
        "Aurelia's Vindicator" => {
            let y = t.add(db, B, BAL, Battlefield);
            let c = t.add(db, A, n, Hand);
            let z = t.mask(c);
            t.aim = O(y);
            let mut a = t
                .legal(z)
                .into_iter()
                .find(|v| matches!(v, Action::Activate { .. }))
                .unwrap();
            if let Action::Activate { choices, .. } = &mut a {
                choices.x = 1;
            }
            t.run(a);
            let e = t.zone(y, Exile);
            let c = z;
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            t.zone(e, Hand);
        }
        "Aurelia, the Law Above" => {
            for size in [2, 3, 4, 5] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                let v: Vec<_> = (0..size).map(|_| t.add(db, A, BEAR, Battlefield)).collect();
                t.group(&v);
                t.hands(usize::from(size >= 3), 0);
                if size == 5 {
                    t.life(43, 37)
                } else {
                    t.life(40, 40)
                }
            }
        }
        "Baral and Kari Zev" => {
            let c = t.add(db, A, n, Battlefield);
            let sh = t.add(db, A, SH, Hand);
            t.spell(sh, P(B));
            let v = t.token("Monkey", 2, 1);
            t.has(v, "Haste");
            let sh = t.add(db, A, SH, Hand);
            t.spell(sh, P(B));
            t.tokens("Monkey", 1);
        }
        "Berserk Murlodont" => {
            let c = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            let y2 = t.add(db, B, BEAR, Battlefield);
            let x = t.add(db, A, BAL, Battlefield);
            t.attack(x);
            assert!(t.blocks(x, y));
            t.run(Action::DeclareBlockers {
                blocks: vec![(y, x), (y2, x)],
            });
            t.pt(x, 6, 6);
        }
        "Bessie, the Doctor's Roadster" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            let z = t.add(db, A, "Jenova, Ancient Calamity", Battlefield);
            t.prefer = BEAR;
            t.act(c);
            t.aim = O(z);
            t.group(&[c, z]);
            assert!(!t.blocks(z, y));
        }
        "Bhaal, Lord of Murder" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            t.aim = O(y);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.ctr(y, 1);
            t.pt(y, 5, 5);
        }
        "Bifur, Melodic Rider" => {
            let x = t.add(db, A, BEAR, Battlefield);
            t.aim = O(x);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.ctr(x, 1);
            t.next();
            t.attack(c);
            t.ctr(x, 2);
        }
        "Bloodcrazed Socialite" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.tokens("Blood", 1);
            t.next();
            t.attack(c);
            t.tokens("Blood", 0);
            t.pt(c, 5, 5);
            t.phase(B, Step::Main1);
            t.pt(c, 3, 3);
        }
        "Bloodline Pretender" => {
            t.prefer = "Bear";
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let a = t.add(db, A, DRAKE, Hand);
            t.cast(a);
            t.pt(c, 2, 2);
            let b = t.add(db, A, BEAR, Hand);
            t.cast(b);
            t.pt(c, 3, 3);
        }
        "Body Snatcher" => {
            for yes in [false, true] {
                let mut t = t.clone();
                if yes {
                    t.add(db, A, BEAR, Hand);
                }
                let c = t.add(db, A, n, Hand);
                t.cast(c);
                if yes {
                    let c = t.find(A, n);
                    t.dead(A, BEAR);
                    let k = t.add(db, A, "Murder", Hand);
                    t.spell(k, O(c));
                    t.check(t.last(c), Exile);
                    t.find(A, BEAR);
                } else {
                    t.check(t.last(c), Exile);
                }
            }
        }
        "Bone Rattler" => {
            let c = t.add(db, A, n, Battlefield);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            t.check(t.last(c), Exile);
            assert_eq!(
                t.count(&t.g.player(A).graveyard, "Reassembling Skeleton"),
                4
            );
        }
        "Bortuk Bonerattle" => {
            for card in [BEAR, "Craw Wurm"] {
                let mut t = t.clone();
                let z = t.add(db, A, card, Graveyard);
                let entry = t.add(db, A, n, Hand);
                t.cast(entry);
                let c = t.find(A, n);
                t.zone(z, if card == BEAR { Battlefield } else { Hand });
            }
        }
        "Brain Gorgers" => {
            let y = t.add(db, B, BAL, Battlefield);
            let c = t.add(db, A, n, Hand);
            t.cast(c);
            t.zone(y, Graveyard);
            t.dead(A, n);
        }
        "Brass Herald" => {
            t.prefer = "Bear";
            for a in [BEAR, MEM, BEAR, I] {
                t.add(db, A, a, Library);
            }
            let x = t.add(db, A, BEAR, Battlefield);
            let y = t.add(db, B, BEAR, Battlefield);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.hands(2, 0);
            assert_eq!(t.count(&t.g.player(A).hand, BEAR), 2);
            assert_eq!(t.lib(A), 32);
            t.pt(x, 3, 3);
            t.pt(y, 3, 3);
        }
        "Brine Elemental" => {
            t.phase(B, Step::Main1);
            let v = t.add(db, B, BEAR, Hand);
            t.cast(v);
            t.phase(A, Step::Main1);
            let old: Vec<_> =
                t.g.battlefield
                    .iter()
                    .copied()
                    .filter(|&z| t.g.obj(z).controller == B && t.g.obj(z).tapped)
                    .collect();
            assert!(!old.is_empty());
            let c = t.add(db, A, n, Hand);
            t.flip(c);
            t.phase(B, Step::Main1);
            for x in old {
                t.tap(x, true);
            }
        }
        "Bringer of the Red Dawn" => {
            let y = t.add(db, B, BAL, Battlefield);
            let c = t.add(db, A, n, Battlefield);
            t.aim = O(y);
            t.up();
            t.has(y, "Haste");
            assert_eq!(t.g.obj(y).controller, A);
            t.phase(B, Step::Main1);
            assert_eq!(t.g.obj(y).controller, B);
        }
        "Cabaretti Ascendancy" => {
            for n1 in [BEAR, I] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                t.add(db, A, n1, Library);
                t.up();
                if n1 == BEAR {
                    t.held(A, n1)
                } else {
                    t.hands(0, 1);
                }
            }
        }
        "Caldera Breaker" => {
            let y = t.add(db, B, BAL, Battlefield);
            t.aim = O(y);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.zone(y, Graveyard);
            assert_eq!(t.g.player(A).exile.len(), 6);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            assert_eq!(t.count(&t.g.battlefield, R), 11);
            assert_eq!(t.count(&t.g.player(A).library, "Volcanic Geyser"), 4);
        }
        "Call to the Grave" => {
            let c = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, BEAR, Battlefield);
            t.add(db, A, ZOMBIE, Battlefield);
            t.phase(B, Step::Upkeep);
            t.zone(y, Graveyard);
            t.up();
            t.still(c);
            t.find(A, ZOMBIE);
            let x = t.find(A, ZOMBIE);
            t.phase(A, Step::Main1);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.end();
            t.zone(c, Graveyard);
        }
        "Campsite Cuisine" => {
            for k in 0..=2 {
                let mut t = t.clone();
                let x = t.add(db, A, BEAR, Battlefield);
                let entry = t.add(db, A, n, Hand);
                t.cast(entry);
                let c = t.find(A, n);
                let a = t.add(db, A, "Isamaru, Hound of Konda", Hand);
                t.cast(a);
                t.tokens("Food", 2);
                t.next();
                let y = t.find(A, "Isamaru, Hound of Konda");
                t.count = Some(k);
                t.aim = O(x);
                t.all = true;
                t.group(&[x, y]);
                t.tokens("Food", 2 - k);
                for (i, z) in [x, y].into_iter().enumerate() {
                    let v = if i < k { 5 } else { 2 };
                    t.pt(z, v, v);
                    assert_eq!(t.kw(z, "Trample"), i < k);
                    assert_eq!(t.kw(z, "Indestructible"), i < k);
                }
            }
        }
        "Canal Courier" => {
            for split in [true, false] {
                let mut t = t.clone();
                let entry = t.add(db, A, n, Hand);
                t.cast(entry);
                let c = t.find(A, n);
                t.end();
                t.hands(1, 0);
                t.next();
                let x = t.add(db, A, BEAR, Battlefield);
                let y = t.add(db, B, BAL, Battlefield);
                t.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
                t.run(Action::DeclareAttackers {
                    attackers: vec![(c, P(B)), (x, P(if split { C } else { B }))],
                });
                assert_eq!(t.blocks(c, y), !split);
            }
        }
        "Celebrate the Mountain-king" => {
            let y = t.add(db, B, BAL, Battlefield);
            t.aim = O(y);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let z = t.zone(y, Exile);
            let k = t.add(db, A, "Disenchant", Hand);
            t.spell(k, O(c));
            t.zone(z, Battlefield);
        }
        "Cemetery Illuminator" => {
            let z = t.add(db, B, BAL, Graveyard);
            t.add(db, A, BEAR, Library);
            let x = t.add(db, A, V, Library);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.zone(z, Exile);
            assert!(t.can(x));
            t.free(x);
            let x = *t.g.player(A).library.last().unwrap();
            assert!(!t.can(x));
            let v = t.add(db, B, BEAR, Graveyard);
            t.next();
            t.attack(c);
            t.zone(v, Exile);
        }
        "Chalice of the Void" => {
            let c = t.add(db, A, n, Hand);
            t.cast_x(c, 1);
            let x = t.find(A, n);
            t.ctr(x, 1);
            let sh = t.add(db, A, SH, Hand);
            t.spell(sh, P(B));
            t.life(40, 40);
            let b = t.add(db, A, BEAR, Hand);
            t.cast(b);
            t.find(A, BEAR);
        }
        "Champion of the Clachan" => {
            let x = t.add(db, A, "Goldmeadow Harrier", Battlefield);
            let c = t.add(db, A, n, Hand);
            t.free(c);
            let c = t.find(A, n);
            let z = t.add(db, A, "Goldmeadow Harrier", Hand);
            t.cast(z);
            t.pt(t.find(A, "Goldmeadow Harrier"), 2, 2);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            t.held(A, "Goldmeadow Harrier");
        }
        "Champion of the Path" => {
            let v = t.add(db, A, "Air Elemental", Hand);
            let c = t.add(db, A, n, Hand);
            t.free(c);
            let c = t.find(A, n);
            let z = t.add(db, A, "Air Elemental", Hand);
            t.cast(z);
            t.life(40, 36);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            t.held(A, "Air Elemental");
        }
        "Champions of the Shoal" => {
            let v = t.add(db, A, "Merfolk of the Pearl Trident", Hand);
            let y = t.add(db, B, BAL, Battlefield);
            t.aim = O(y);
            let c = t.add(db, A, n, Hand);
            t.free(c);
            let c = t.find(A, n);
            t.tap(y, true);
            t.ctr(y, 1);
            t.next();
            t.attack(c);
            t.ctr(y, 1);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            t.held(A, "Merfolk of the Pearl Trident");
        }
        "Charred Graverobber" => {
            t.add(db, A, S, Battlefield);
            t.add(db, A, S, Battlefield);
            let v = t.add(db, A, "Anowon, the Ruin Thief", Graveyard);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.zone(v, Hand);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            let z = t.last(c);
            for _ in 0..4 {
                t.add(db, A, I, Graveyard);
            }
            assert!(t.can(z));
            t.free(z);
            t.ctr(t.find(A, n), 1);
        }
        "Chief of the Wilds" => {
            let c = t.add(db, A, n, Battlefield);
            let z = t.add(db, A, "Rhovanion Rampager", Hand);
            t.cast(z);
            t.ctr(c, 2);
        }
        "Chronicle of Victory" => {
            t.prefer = "Bear";
            let x = t.add(db, A, BEAR, Battlefield);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.pt(x, 4, 4);
            t.has(x, "FirstStrike");
            t.has(x, "Trample");
            for (card, size) in [(DRAKE, 0), (BEAR, 1)] {
                let b = t.add(db, A, card, Hand);
                t.cast(b);
                assert_eq!(t.hand(A), size);
            }
        }
        "Clambassadors" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            t.prefer = BEAR;
            t.hit(c);
            assert_eq!(t.g.obj(x).controller, B);
        }
        "Class-4 Tactical Cube" => {
            let x = t.add(db, A, "Craw Wurm", Battlefield);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.tokens("Borg", 2);
            t.act(c);
            t.ctr(c, 6);
            t.next();
            t.act(c);
            t.has(c, "Flying");
            for z in t.tokens("Borg", 2) {
                t.pt(z, 2, 2);
            }
        }
        "Cleopatra, Exiled Pharaoh" => {
            let x = t.add(db, A, "Jenova, Ancient Calamity", Battlefield);
            let c = t.add(db, A, n, Battlefield);
            t.aim = O(x);
            t.end();
            t.ctr(x, 1);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.hands(1, 0);
            t.life(38, 40);
        }
        "Cloud, Ex-SOLDIER" => {
            let z = t.add(db, A, AX, Battlefield);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            assert_eq!(t.g.obj(z).attached_to, Some(c));
            t.attack(c);
            t.hands(1, 0);
            t.tokens("Treasure", 0);
            t.next();
            let a = t.add(db, A, AX, Battlefield);
            t.equip(a, c);
            t.attack(c);
            t.tokens("Treasure", 2);
        }
        "Cloud, Midgar Mercenary" => {
            t.add(db, A, "Lothlórien Blade", Library);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.held(A, "Lothlórien Blade");
            let h = t.add(db, A, "Lothlórien Blade", Hand);
            t.cast(h);
            let z = t.find(A, "Lothlórien Blade");
            t.equip(z, c);
            t.next();
            let y = t.add(db, B, BAL, Battlefield);
            t.aim = O(y);
            t.attack(c);
            t.zone(y, Graveyard);
        }
        "Coati Scavenger" => {
            for count in [3, 4] {
                let mut t = t.clone();
                let y = t.add(db, B, BAL, Battlefield);
                for _ in 0..count {
                    t.add(db, A, BEAR, Graveyard);
                }
                t.aim = O(y);
                let entry = t.add(db, A, n, Hand);
                t.cast(entry);
                let c = t.find(A, n);
                if n == "Coati Scavenger" {
                    assert_eq!(t.hand(A), usize::from(count == 4))
                } else if count == 4 {
                    t.zone(y, Hand);
                } else {
                    t.still(y)
                }
            }
        }
        "Colorstorm Stallion" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let sh = t.add(db, A, SH, Hand);
            t.spell(sh, P(B));
            t.pt(c, 4, 4);
            let z = t.add(db, A, "Lava Axe", Hand);
            t.spell(z, P(B));
            t.pt(c, 5, 5);
            assert_eq!(t.count(&t.g.battlefield, n), 2);
        }
        "Conspiracy Theorist" => {
            let c = t.add(db, A, n, Battlefield);
            let z = t.add(db, A, BEAR, Hand);
            t.attack(c);
            t.phase(A, Step::Main2);
            t.hands(1, 0);
            let z = t.last(z);
            t.check(z, Exile);
            t.free(z);
            t.find(A, BEAR);
        }
        "Conversion" => {
            for pay in [false, true] {
                let mut t = t.clone();
                t.yes = pay;
                let c = t.add(db, A, n, Battlefield);
                let v = t.find(A, R);
                assert!(t.kind(v, "Plains"));
                t.up();
                if pay {
                    t.still(c)
                } else {
                    t.zone(c, Graveyard);
                    assert!(t.kind(v, "Mountain"));
                }
            }
        }
        "Corpse Appraiser" => {
            let x = t.add(db, B, BEAR, Graveyard);
            t.add(db, A, V, Library);
            t.add(db, A, I, Library);
            t.add(db, A, S, Library);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.zone(x, Exile);
            t.hands(1, 0);
            assert_eq!(t.lib(A), 30);
            assert_eq!(t.g.player(A).graveyard.len(), 2);
        }
        "Corpseweaver Prodigy" => {
            let c = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(y));
            t.zone(y, Exile);
            let z = t.add(db, A, "Revitalize", Hand);
            t.cast(z);
            t.phase(A, Step::Main2);
            t.dead(A, "Bridge from Below");
        }
        "Cosmos Elixir" => {
            let c = t.add(db, A, n, Battlefield);
            t.end();
            t.life(22, 40);
            t.hands(0, 0);
            t.next();
            t.end();
            t.life(22, 40);
            t.hands(2, 1);
        }
        "Council of Echoes" => {
            for count in [3, 4] {
                let mut t = t.clone();
                let y = t.add(db, B, BAL, Battlefield);
                for _ in 0..count {
                    t.add(db, A, BEAR, Graveyard);
                }
                t.aim = O(y);
                let entry = t.add(db, A, n, Hand);
                t.cast(entry);
                let c = t.find(A, n);
                if n == "Coati Scavenger" {
                    assert_eq!(t.hand(A), usize::from(count == 4))
                } else if count == 4 {
                    t.zone(y, Hand);
                } else {
                    t.still(y)
                }
            }
        }
        "Counterbalance" => {
            for top in [MEM, BEAR] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                t.add(db, A, top, Library);
                let y = t.add(db, B, MEM, Hand);
                t.phase(B, Step::Main1);
                t.cast(y);
                if top == MEM {
                    t.dead(B, MEM)
                } else {
                    t.find(B, MEM);
                }
            }
        }
        "Courser of Kruphix" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, F, Library);
            assert!(t.can(x));
            t.land(x);
            t.life(41, 40);
            t.find(A, F);
        }
        "Creakwood Safewright" => {
            for present in [false, true] {
                let mut t = t.clone();
                if present {
                    t.add(db, A, "Llanowar Elves", Graveyard);
                }
                let entry = t.add(db, A, n, Hand);
                t.cast(entry);
                let c = t.find(A, n);
                t.pt(c, 2, 2);
                t.end();
                let v = if present { 3 } else { 2 };
                t.pt(c, v, v);
            }
        }
        "Crosis, the Purger" => {
            let c = t.add(db, A, n, Battlefield);
            t.add(db, B, SH, Hand);
            t.add(db, B, BEAR, Hand);
            t.hit(c);
            t.dead(B, SH);
            t.held(B, BEAR);
        }
        "Cruel Reality" => {
            for has in [false, true] {
                let mut t = t.clone();
                if has {
                    t.add(db, B, BEAR, Battlefield);
                }
                let entry = t.add(db, A, n, Hand);
                t.spell(entry, P(B));
                let c = t.find(A, n);
                t.phase(B, Step::Upkeep);
                if has {
                    t.dead(B, BEAR);
                    t.life(40, 40)
                } else {
                    t.life(40, 35)
                }
            }
        }
        "Crusher Zendikon" => {
            let c = t.add(db, A, n, Hand);
            let x = t.find(A, F);
            t.spell(c, O(x));
            t.pt(x, 4, 2);
            t.has(x, "Trample");
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.held(A, F);
        }
        "Curator of Destinies" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            assert_eq!(t.lib(A), 25);
            assert_eq!(t.hand(A) + t.g.player(A).graveyard.len(), 5);
        }
        "Curious Obsession" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let c = t.add(db, A, n, Hand);
            t.spell(c, O(x));
            let c = t.find(A, n);
            t.pt(x, 3, 3);
            t.hit(x);
            t.hands(1, 0);
            t.end();
            t.still(c);
            t.next();
            t.end();
            t.zone(c, Graveyard);
        }
        "Curse of Fool's Wisdom" => {
            let entry = t.add(db, A, n, Hand);
            t.spell(entry, P(B));
            let c = t.find(A, n);
            t.phase(B, Step::Main1);
            t.life(42, 38);
        }
        "Curse of Misfortunes" => {
            t.add(db, A, "Curse of the Pierced Heart", Library);
            let entry = t.add(db, A, n, Hand);
            t.spell(entry, P(B));
            let c = t.find(A, n);
            t.up();
            t.find(A, "Curse of the Pierced Heart");
            t.phase(B, Step::Upkeep);
            t.life(40, 39);
        }
        "Curse of Thirst" => {
            let entry = t.add(db, A, n, Hand);
            t.spell(entry, P(B));
            let c = t.find(A, n);
            t.phase(B, Step::Upkeep);
            t.life(40, 39);
        }
        "Curse of Verbosity" => {
            let entry = t.add(db, A, n, Hand);
            t.spell(entry, P(B));
            let c = t.find(A, n);
            let x = t.add(db, A, BEAR, Battlefield);
            t.attack(x);
            t.hands(1, 0);
        }
        "Curse of Vitality" => {
            let entry = t.add(db, A, n, Hand);
            t.spell(entry, P(B));
            let c = t.find(A, n);
            let x = t.add(db, A, BEAR, Battlefield);
            t.attack(x);
            t.life(42, 40);
        }
        "Curse of the Bloody Tome" => {
            let entry = t.add(db, A, n, Hand);
            t.spell(entry, P(B));
            let c = t.find(A, n);
            t.phase(B, Step::Upkeep);
            assert_eq!(t.g.player(B).graveyard.len(), 2);
            assert_eq!(t.lib(B), 28);
        }
        "Curse of the Forsaken" => {
            let entry = t.add(db, A, n, Hand);
            t.spell(entry, P(B));
            let c = t.find(A, n);
            let x = t.add(db, A, BEAR, Battlefield);
            let y = t.add(db, A, BEAR, Battlefield);
            t.group(&[x, y]);
            t.life(42, 40);
        }
        "Curse of the Pierced Heart" => {
            let entry = t.add(db, A, n, Hand);
            t.spell(entry, P(B));
            let c = t.find(A, n);
            t.phase(B, Step::Upkeep);
            t.life(40, 39);
        }
        "Dance of the Dead" => {
            for pay in [true, false] {
                let mut t = t.clone();
                let x = t.add(db, B, BEAR, Graveyard);
                let c = t.add(db, A, n, Hand);
                t.spell(c, O(x));
                let c = t.find(A, n);
                let v = t.find(A, BEAR);
                t.tap(v, true);
                t.pt(v, 3, 3);
                t.yes = pay;
                t.up();
                t.tap(v, !pay);
                let k = t.add(db, A, "Disenchant", Hand);
                t.spell(k, O(c));
                t.dead(B, BEAR);
            }
        }
        "Daredevil, Man Without Fear" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let x = t.add(db, A, MEM, Library);
            t.attack(c);
            t.phase(A, Step::Main2);
            let x = t.zone(x, Exile);
            t.free(x);
            t.find(A, MEM);
            t.pt(c, 3, 4);
            t.next();
            t.add(db, A, n, Library);
            t.attack(c);
            t.pt(c, 5, 5);
            t.phase(B, Step::Main1);
            t.pt(c, 3, 4);
        }
        "Dawnsire, Sunstar Dreadnought" => {
            t.add(db, A, "Worldspine Wurm", Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            let c = t.add(db, A, n, Battlefield);
            t.aim = O(y);
            t.act(c);
            t.ctr(c, 15);
            t.attack(x);
            t.zone(y, Graveyard);
        }
        "De-evolve" => {
            let y = t.add(db, B, BAL, Battlefield);
            let c = t.add(db, A, n, Hand);
            t.spell(c, O(y));
            t.pt(y, 0, 4);
            assert!(t.kind(y, "Salamander"));
            for _ in 0..7 {
                t.add(db, A, F, Graveyard);
            }
            t.phase(B, Step::Upkeep);
            t.zone(y, Exile);
        }
        "Debris Field Crusher" => {
            t.add(db, A, "Terra Stomper", Battlefield);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.life(40, 37);
            t.act(c);
            t.has(c, "Flying");
            t.pt(c, 1, 5);
            t.act(c);
            t.pt(c, 3, 5);
        }
        "Deepfathom Echo" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let c = t.add(db, A, n, Battlefield);
            t.add(db, A, I, Library);
            t.aim = O(x);
            t.phase(A, Step::BeginCombat);
            t.held(A, I);
            t.pt(c, 2, 2);
            t.phase(B, Step::Main1);
            t.pt(c, 4, 4);
        }
        "Deluge Virtuoso" => {
            let y = t.add(db, B, BAL, Battlefield);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.tap(y, true);
            t.ctr(y, 1);
            let sh = t.add(db, A, SH, Hand);
            t.spell(sh, P(B));
            t.pt(c, 3, 3);
            let z = t.add(db, A, "Lava Axe", Hand);
            t.spell(z, P(B));
            t.pt(c, 5, 5);
        }
        "Descendant of Masumaro" => {
            let c = t.add(db, A, n, Battlefield);
            for _ in 0..4 {
                t.add(db, A, F, Hand);
            }
            t.add(db, B, I, Hand);
            t.up();
            t.pt(c, 3, 3);
        }
        "Descendants' Fury" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            let z = t.add(db, A, BEAR, Library);
            t.add(db, A, V, Library);
            t.hit(x);
            t.zone(x, Graveyard);
            t.zone(z, Battlefield);
        }
        "Diseased Vermin" => {
            let c = t.add(db, A, n, Battlefield);
            t.hit(c);
            t.ctr(c, 1);
            t.up();
            t.life(40, 38);
        }
        "Don & Leo, Problem Solvers" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let y = t.add(db, A, AX, Battlefield);
            let c = t.add(db, A, n, Battlefield);
            t.all = true;
            t.aim = O(x);
            t.end();
            assert_ne!(t.find(A, BEAR), x);
            assert_ne!(t.find(A, AX), y);
        }
        "Donnie & April, Adorkable Duo" => {
            t.count = Some(1);
            t.all = true;
            let z = t.add(db, A, SH, Graveyard);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.zone(z, Hand);
            t.hands(1, 2);
        }
        "Doom Foretold" => {
            for has in [false, true] {
                let mut t = t.clone();
                if has {
                    t.add(db, B, BEAR, Battlefield);
                }
                let c = t.add(db, A, n, Battlefield);
                t.phase(B, Step::Upkeep);
                if has {
                    t.dead(B, BEAR);
                    t.still(c);
                } else {
                    t.zone(c, Graveyard);
                    t.life(42, 38);
                    t.hands(1, 0);
                    let x = t.token("Knight", 2, 2);
                    t.has(x, "Vigilance");
                }
            }
        }
        "Doomsday Excruciator" => {
            t.add(db, A, S, Battlefield);
            t.add(db, A, S, Battlefield);
            let mut z = t.clone();
            let _ = z.add(db, A, n, Battlefield);
            assert_eq!(z.lib(A), 30);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            for p in [A, B] {
                assert_eq!(t.lib(p), 6);
                assert_eq!(t.g.player(p).exile.len(), 24);
            }
            t.up();
            t.hands(1, 1);
        }
        "Doomskar Warrior" => {
            let x = t.add(db, A, BEAR, Battlefield);
            t.aim = O(x);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.pt(x, 3, 3);
            t.hit(x);
            t.hands(1, 0);
        }
        "Door of Destinies" => {
            t.prefer = "Bear";
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let x = t.add(db, A, BEAR, Battlefield);
            for (card, num) in [(DRAKE, 0), (BEAR, 1), (BEAR, 2)] {
                let a = t.add(db, A, card, Hand);
                t.cast(a);
                t.ctr(c, num);
                t.pt(x, 2 + num, 2 + num);
            }
        }
        "Draconic Destiny" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let c = t.add(db, A, n, Hand);
            t.spell(c, O(x));
            t.has(x, "Flying");
            t.has(x, "Haste");
            assert!(t.kind(x, "Dragon"));
            t.pt(x, 3, 3);
            t.act(x);
            t.pt(x, 4, 3);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.held(A, n);
        }
        "Dragon Mantle" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let c = t.add(db, A, n, Hand);
            t.spell(c, O(x));
            t.hands(1, 0);
            t.act(x);
            t.pt(x, 3, 2);
            t.phase(B, Step::Main1);
            t.pt(x, 2, 2);
        }
        "Dragon Tempest" => {
            let c = t.add(db, A, n, Battlefield);
            let z = t.add(db, A, "Shivan Dragon", Hand);
            t.cast(z);
            t.has(t.find(A, "Shivan Dragon"), "Haste");
            t.life(40, 39);
        }
        "Dragon's Smile" => {
            let c = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, BAL, Battlefield);
            t.act(c);
            t.tap(y, true);
            t.add(db, B, MEM, Library);
            t.add(db, B, BEAR, Library);
            t.add(db, B, I, Library);
            t.hit(c);
            assert_eq!(t.g.player(B).exile.len(), 4);
            let z = t.g.player(B).exile.clone();
            let x = *z.iter().find(|&&x| t.name(x) == BEAR).unwrap();
            assert!(t.legal(x).len() > 1);
            t.free(x);
            t.find(A, BEAR);
        }
        "Echoes of Eternity" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, MEM, Hand);
            t.cast(x);
            assert_eq!(t.count(&t.g.battlefield, MEM), 2);
            let x = t.add(db, A, "Solemn Simulacrum", Hand);
            t.cast(x);
            assert_eq!(t.count(&t.g.battlefield, "Solemn Simulacrum"), 2);
            assert_eq!(t.lib(A), 26);
        }
        "Effie, Fast Learner" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            let z = t.add(db, A, BAL, Battlefield);
            t.add(db, A, n, Library);
            t.group(&[x, c, z]);
            t.phase(A, Step::Main2);
            t.ctr(x, 1);
            t.ctr(c, 1);
            t.ctr(z, 1);
            t.held(A, n);
        }
        "Elemental Expressionist" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            t.aim = O(x);
            let sh = t.add(db, A, SH, Hand);
            t.spell(sh, O(x));
            t.zone(x, Exile);
            t.token("Elemental", 4, 4);
        }
        "Emeria Shepherd" => {
            for land in [F, W] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                let v = t.add(db, A, BEAR, Graveyard);
                let l = t.add(db, A, land, Hand);
                t.land(l);
                t.zone(v, if land == W { Battlefield } else { Hand });
            }
        }
        "Emperor Mihail II" => {
            let c = t.add(db, A, n, Battlefield);
            let v = t.add(db, A, "Merfolk of the Pearl Trident", Library);
            assert!(t.can(v));
            t.free(v);
            t.token("Merfolk", 1, 1);
            let h = t.add(db, A, BEAR, Library);
            assert!(!t.can(h));
        }
        "Ennis, Debate Moderator" => {
            let x = t.add(db, A, BEAR, Battlefield);
            t.aim = O(x);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let u = t.zone(x, Exile);
            t.ctr(c, 0);
            t.end();
            t.zone(u, Battlefield);
            t.ctr(c, 1);
        }
        "Escape Protocol" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            t.aim = O(x);
            let cyc = t.add(db, A, "Street Wraith", Hand);
            t.act(cyc);
            let v = t.last(x);
            assert_ne!(x, v);
            t.still(v);
        }
        "Etched Slith" => {
            let c = t.add(db, A, n, Battlefield);
            let z = t.add(db, A, "Hangarback Walker", Hand);
            t.cast_x(z, 2);
            let x = t.find(A, "Hangarback Walker");
            t.aim = O(x);
            t.hit(c);
            t.ctr(c, 1);
            t.ctr(x, 1);
        }
        "Eternity Vessel" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.ctr(c, 40);
            let cyc = t.add(db, A, "Street Wraith", Hand);
            t.act(cyc);
            t.life(38, 40);
            let l = t.add(db, A, F, Hand);
            t.land(l);
            t.life(40, 40);
        }
        "Evolved Spinoderm" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            for j in (1..=4).rev() {
                t.ctr(c, j);
                assert_eq!(t.kw(c, "Hexproof"), j > 2);
                assert_eq!(t.kw(c, "Trample"), j <= 2);
                t.up();
            }
            t.zone(c, Graveyard);
        }
        "Exemplar of Strength" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.pt(c, 1, 1);
            t.next();
            t.attack(c);
            t.pt(c, 2, 2);
            t.life(41, 40);
        }
        "Faceless Agent" => {
            t.add(db, A, BEAR, Library);
            t.add(db, A, BEAR, Library);
            t.add(db, A, BAL, Library);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.held(A, BEAR);
            assert!(t.kind(c, "Shapeshifter"));
        }
        "Faerie Artisans" => {
            let c = t.add(db, A, n, Battlefield);
            t.phase(B, Step::Main1);
            for (name, kind, size) in [(BEAR, "Bear", 2), (V, "Human", 2)] {
                let a = t.add(db, B, name, Hand);
                t.cast(a);
                let x = t.tokens(kind, 1)[0];
                assert_eq!(t.pow(x), size);
                assert!(t.g.characteristics(x).types.has(CardType::Artifact));
            }
            t.tokens("Bear", 0);
        }
        "Faith of the Devoted" => {
            for pay in [false, true] {
                let mut t = t.clone();
                t.yes = pay;
                let c = t.add(db, A, n, Battlefield);
                let cyc = t.add(db, A, "Street Wraith", Hand);
                t.act(cyc);
                if pay {
                    t.life(40, 38)
                } else {
                    t.life(38, 40)
                }
            }
        }
        "Faith's Fetters" => {
            let x = t.add(db, A, "Shivan Dragon", Battlefield);
            assert!(!t.legal(x).is_empty());
            let c = t.add(db, A, n, Hand);
            t.spell(c, O(x));
            t.life(44, 40);
            assert!(t.legal(x).is_empty());
            t.until(|g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. }) || g.step == Step::Main2
            });
            assert!(t
                .g
                .clone()
                .submit(
                    A,
                    Action::DeclareAttackers {
                        attackers: vec![(x, P(B))]
                    }
                )
                .is_err());
        }
        "Fallen Ideal" => {
            t.add(db, A, MEM, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            let c = t.add(db, A, n, Hand);
            t.spell(c, O(x));
            let c = t.find(A, n);
            t.has(x, "Flying");
            t.prefer = MEM;
            t.act(x);
            t.pt(x, 4, 3);
            let k = t.add(db, A, "Disenchant", Hand);
            t.spell(k, O(c));
            t.held(A, n);
        }
        "Favored Hoplite" => {
            let c = t.add(db, A, n, Battlefield);
            let l = t.add(db, A, SH, Hand);
            t.spell(l, O(c));
            t.pt(c, 2, 3);
            let l = t.add(db, A, "Lightning Bolt", Hand);
            t.spell(l, O(c));
            t.pt(c, 3, 4);
            t.phase(B, Step::Main1);
            t.still(c);
        }
        "Fire Lord Zuko" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            let z = t.add(db, A, "Rocco, Street Chef", Battlefield);
            t.add(db, A, MEM, Library);
            t.end();
            t.next();
            let x1 = t.g.player(A).exile[0];
            t.aim = O(z);
            t.free(x1);
            t.ctr(x, 1);
            t.ctr(c, 1);
        }
        "Fishing Gear" => {
            for top in [MEM, SH] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                let x = t.add(db, A, BEAR, Battlefield);
                t.equip(c, x);
                t.add(db, B, top, Library);
                t.hit(x);
                if top == MEM {
                    t.find(A, MEM);
                } else {
                    t.token("Fish", 1, 1);
                }
            }
        }
        "Flamerush Rider" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let c = t.add(db, A, n, Hand);
            let a = t
                .legal(c)
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..}if choices.alt.is_some()))
                .unwrap();
            t.run(a);
            let c = t.find(A, n);
            t.aim = O(x);
            t.group(&[c, x]);
            let z = t.token("Bear", 2, 2);
            t.tap(z, true);
            t.phase(A, Step::Main2);
            t.tokens("Bear", 0);
            t.end();
            t.held(A, n);
        }
        "Flameskull" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, MEM, Library);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            let q = t.last(c);
            t.check(q, Exile);
            let z = t.zone(x, Exile);
            assert!(t.can(q) && t.can(z));
            t.free(z);
            assert!(!t.can(q));
            let y = t.add(db, B, n, Battlefield);
            let a = t.add(db, A, BEAR, Battlefield);
            t.attack(a);
            assert!(!t.blocks(a, y));
        }
        "Flametongue Yearling" => {
            for k in [0, 2] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Hand);
                let y = t.add(db, B, BAL, Battlefield);
                t.aim = O(y);
                let mut a = Action::cast(c, vec![]);
                if let Action::Cast { choices, .. } = &mut a {
                    choices.times = k;
                }
                t.run(a);
                let z = t.find(A, n);
                t.ctr(z, k as i32);
                if k == 0 {
                    t.still(y);
                } else {
                    t.zone(y, Graveyard);
                }
            }
        }
        "Foundry Groundbreaker" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            assert_eq!(t.g.battlefield.len(), 31);
            assert_eq!(t.count(&t.g.battlefield, "Mishra's Foundry"), 2);
            for &i in &t.g.battlefield {
                if t.name(i) == "Mishra's Foundry" {
                    t.tap(i, true)
                }
            }
        }
        "Fraying Sanity" => {
            let entry = t.add(db, A, n, Hand);
            t.spell(entry, P(B));
            let c = t.find(A, n);
            let y = t.add(db, B, BAL, Battlefield);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(y));
            t.end();
            assert_eq!(t.lib(B), 29);
        }
        "From the Rubble" => {
            t.prefer = "Bear";
            let x = t.add(db, A, BEAR, Graveyard);
            let y = t.add(db, A, DRAKE, Graveyard);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.end();
            let x = t.zone(x, Battlefield);
            t.check(y, Graveyard);
            t.ctr(x, 1);
            t.next();
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.zone(x, Exile);
        }
        "Frontline Heroism" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let x = t.token("Soldier", 1, 1);
            t.has(x, "Haste");
            let l = t.add(db, A, G, Hand);
            t.spell(l, O(x));
            for id in t.tokens("Soldier", 2) {
                t.pt(id, 4, 4);
                t.has(id, "Haste")
            }
        }
        "Game Preserve" => {
            for card in [V, SH] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                let x = t.add(db, A, BEAR, Library);
                let y = t.add(db, B, card, Library);
                t.add(db, B, I, Library);
                t.up();
                if card == V {
                    t.zone(x, Battlefield);
                    t.zone(y, Battlefield);
                } else {
                    t.check(x, Library);
                    t.check(y, Library);
                }
            }
        }
        "Gateway Sneak" => {
            for land in [F, "Dimir Guildgate"] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                let y = t.add(db, B, BAL, Battlefield);
                let l = t.add(db, A, land, Hand);
                t.land(l);
                t.attack(c);
                assert_eq!(t.blocks(c, y), land == F);
                t.phase(A, Step::Main2);
                t.hands(1, 0);
            }
        }
        "Gilded Cerodon" => {
            for desert in [0, 1, 2] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                let y = t.add(db, B, BAL, Battlefield);
                if desert == 1 {
                    t.add(db, A, "Desert", Graveyard);
                }
                if desert == 2 {
                    t.add(db, A, "Desert", Battlefield);
                }
                t.aim = O(y);
                t.attack(c);
                assert_eq!(t.blocks(c, y), desert == 0);
            }
        }
        "Gingerbread Cabin" => {
            let c = t.add(db, A, n, Hand);
            t.land(c);
            t.tap(t.find(A, n), false);
            t.tokens("Food", 1);
        }
        "Gisa, Glorious Resurrector" => {
            let c = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(y));
            let v = t.zone(y, Exile);
            t.up();
            let x = t.zone(v, Battlefield);
            assert_eq!(t.g.obj(x).controller, A);
            t.has(x, "Decayed");
        }
        "Glistening Extractor" => {
            for card in [BAL, DRAKE, BEAR, V] {
                t.add(db, A, card, Library);
            }
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            for (k, card) in [BAL, DRAKE, BEAR, V].into_iter().enumerate() {
                t.ctr(c, 4 - k as i32);
                t.up();
                t.held(A, card);
            }
            t.ctr(c, 0);
        }
        "Glitch Interpreter" => {
            let c = t.add(db, A, n, Hand);
            t.cast(c);
            t.held(A, n);
            let z = *t.g.battlefield.last().unwrap();
            assert!(t.g.is_face_down(z));
            t.next();
            let a =
                t.g.player(A)
                    .hand
                    .iter()
                    .copied()
                    .find(|&x| t.name(x) == n)
                    .unwrap();
            t.cast(a);
            t.hit(z);
            t.hands(2, 1);
        }
        "Goblin Dirigible" => {
            for pay in [true, false] {
                let mut t = t.clone();
                t.yes = pay;
                if n == "Jasconian Isle" {
                    let c = t.add(db, A, n, Hand);
                    t.land(c);
                } else {
                    let c = t.add(db, A, n, Battlefield);
                    t.attack(c);
                }
                let c = t.find(A, n);
                t.tap(c, true);
                t.up();
                t.tap(c, !pay);
            }
        }
        "Goblin Grenadiers" => {
            let c = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            t.aim = O(y);
            t.hit(c);
            t.zone(y, Graveyard);
            t.zone(c, Graveyard);
            assert_eq!(t.g.battlefield.len(), 28);
        }
        "Goblin Shrine" => {
            let x = t.add(db, A, "Mons's Goblin Raiders", Battlefield);
            let z = t.find(A, R);
            let c = t.add(db, A, n, Hand);
            t.spell(c, O(z));
            let c = t.find(A, n);
            t.pt(x, 2, 1);
            let k = t.add(db, A, "Disenchant", Hand);
            t.spell(k, O(c));
            t.zone(x, Graveyard);
        }
        "God-Eternal Bontu" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.hands(24, 0);
            assert_eq!(t.g.player(A).graveyard.len(), 24);
            for _ in 0..3 {
                t.add(db, A, S, Battlefield);
            }
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            assert_eq!(t.name(t.g.player(A).library[t.lib(A) - 3]), n);
        }
        "God-Eternal Oketra" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Hand);
            t.cast(x);
            let z = t.token("Zombie", 4, 4);
            t.has(z, "Vigilance");
            t.has(c, "DoubleStrike");
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            assert_eq!(t.name(t.g.player(A).library[t.lib(A) - 3]), n);
        }
        "God-Eternal Rhonas" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.pt(x, 4, 2);
            t.has(x, "Vigilance");
            t.has(c, "Deathtouch");
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            assert_eq!(t.name(t.g.player(A).library[t.lib(A) - 3]), n);
            t.phase(B, Step::Main1);
            t.pt(x, 2, 2);
        }
        "Goldspan Dragon" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let x = c;
            let l = t.add(db, A, G, Hand);
            t.spell(l, O(x));
            t.tokens("Treasure", 1);
            t.attack(c);
            t.tokens("Treasure", 2);
        }
        "Grave Peril" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, ZOMBIE, Hand);
            t.cast(x);
            t.still(c);
            let y = t.add(db, A, BEAR, Hand);
            t.cast(y);
            t.zone(c, Graveyard);
            t.dead(A, BEAR);
        }
        "Greatbow Doyen" => {
            let c = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            t.attack(c);
            assert!(t.blocks(c, y));
            t.run(Action::DeclareBlockers {
                blocks: vec![(y, c)],
            });
            t.phase(A, Step::Main2);
            t.life(40, 38);
        }
        "Green Goblin, Back for More" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Hand);
            let y = t.add(db, B, F, Hand);
            t.phase(A, Step::BeginCombat);
            t.zone(x, Graveyard);
            t.zone(y, Graveyard);
        }
        "Green Goblin, Nemesis" => {
            for card in [F, BEAR] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                let x = t.add(db, A, card, Hand);
                let d = t.add(db, A, "Tormenting Voice", Hand);
                t.free(d);
                t.zone(x, Graveyard);
                if card == F {
                    t.tap(t.tokens("Treasure", 1)[0], true);
                } else {
                    t.ctr(c, 1);
                }
            }
        }
        "Grievous Wound" => {
            let entry = t.add(db, A, n, Hand);
            t.spell(entry, P(B));
            let c = t.find(A, n);
            let sh = t.add(db, A, SH, Hand);
            t.spell(sh, P(B));
            t.life(40, 19);
            let x = t.add(db, B, "Revitalize", Hand);
            t.phase(B, Step::Main1);
            t.cast(x);
            t.life(40, 19);
        }
        "Grim Javelineer" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            t.aim = O(x);
            t.attack(x);
            t.pt(x, 3, 2);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.still(c);
        }
        "Guardian Zendikon" => {
            let c = t.add(db, A, n, Hand);
            let x = t.find(A, F);
            t.spell(c, O(x));
            t.pt(x, 2, 6);
            t.has(x, "Defender");
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.held(A, F);
        }
        "Guardian of Faith" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let y = t.add(db, A, BAL, Battlefield);
            t.all = true;
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            for z in [x, y] {
                assert!(!t.g.battlefield.contains(&z));
            }
            t.next();
            for z in [x, y] {
                assert!(!!t.g.battlefield.contains(&z));
            }
        }
        "Gustha Ebbasdotter" => {
            let c = t.add(db, A, n, Battlefield);
            t.phase(B, Step::Main1);
            for _ in 0..2 {
                let sh = t.add(db, B, MEM, Hand);
                t.cast(sh);
                t.submit(Action::Pass);
                let sh = t.add(db, A, SH, Hand);
                t.spell(sh, P(B));
                t.hands(1, 1);
            }
        }
        "Gwaihir, Greatest of the Eagles" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            t.aim = O(x);
            let a = t.add(db, A, "Revitalize", Hand);
            t.cast(a);
            t.group(&[c, x]);
            t.has(x, "Flying");
            t.end();
            let z = t.token("Bird", 3, 3);
            t.has(z, "Flying");
            t.next();
            t.group(&[z, x]);
            t.has(x, "Flying");
        }
        "Harvest Wurm" => {
            for has in [false, true] {
                let mut t = t.clone();
                if has {
                    t.add(db, A, F, Graveyard);
                }
                let c = t.add(db, A, n, Hand);
                t.cast(c);
                if has {
                    t.held(A, F);
                    t.find(A, n);
                } else {
                    t.dead(A, n);
                }
            }
        }
        "Harvestrite Host" => {
            let x = t.add(db, A, BEAR, Battlefield);
            t.aim = O(x);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.pt(x, 3, 2);
            for p in [4, 5] {
                let z = t.add(db, A, "Warren Elder", Hand);
                t.cast(z);
                t.pt(x, p, 2);
            }
            t.hands(1, 0);
        }
        "Haunted Cadaver" => {
            let c = t.add(db, A, n, Hand);
            let x = t.flip(c);
            for _ in 0..4 {
                t.add(db, B, I, Hand);
            }
            t.next();
            t.hit(x);
            t.zone(x, Graveyard);
            t.hands(1, 2);
        }
        "Hazezon, Shaper of Sand" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, "Desert", Graveyard);
            assert!(t.can(x));
            t.land(x);
            for v in t.tokens("Warrior", 2) {
                t.pt(v, 1, 1);
                assert!(t.kind(v, "Sand"))
            }
        }
        "Heartwood Storyteller" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Hand);
            t.cast(x);
            t.hands(0, 0);
            let sh = t.add(db, A, SH, Hand);
            t.spell(sh, P(B));
            t.hands(0, 1);
            t.phase(B, Step::Main1);
            let y = t.add(db, B, SH, Hand);
            t.spell(y, P(A));
            t.hands(1, 2);
        }
        "Hedonist's Trove" => {
            for n in [MEM, BEAR, F] {
                t.add(db, B, n, Graveyard);
            }
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let z = t.g.player(B).exile.clone();
            assert_eq!(z.len(), 3);
            let find = |n| *z.iter().find(|&&i| t.name(i) == n).unwrap();
            let (x, y, l) = (find(MEM), find(BEAR), find(F));
            assert!(t.can(x) && t.can(y) && t.can(l));
            t.land(l);
            t.free(x);
            assert!(!t.can(y));
            t.next();
            assert!(t.can(y));
        }
        "Heiko Yamazaki, the General" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, MEM, Graveyard);
            assert!(!t.can(x));
            t.attack(c);
            t.phase(A, Step::Main2);
            assert!(t.can(x));
            t.free(x);
            t.find(A, MEM);
        }
        "Heroes in a Half Shell" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.group(&[c]);
            t.tap(c, false);
            t.has(c, "Menace");
            t.has(c, "Trample");
            t.phase(A, Step::Main2);
            t.ctr(c, 1);
            t.hands(1, 0);
        }
        "Hidden Guerrillas" => {
            let c = t.add(db, A, n, Battlefield);
            t.phase(B, Step::Main1);
            let y = t.add(db, B, BEAR, Hand);
            t.cast(y);
            assert!(!t.g.characteristics(c).types.has(CardType::Creature));
            if n == "Hidden Guerrillas" {
                let a = t.add(db, B, MEM, Hand);
                t.cast(a);
                t.pt(c, 5, 3);
                t.has(c, "Trample");
            } else if n == "Hidden Spider" {
                let a = t.add(db, B, DRAKE, Hand);
                t.cast(a);
                t.pt(c, 3, 5);
                t.has(c, "Reach");
            } else {
                let a = t.add(db, B, "Dimir Guildgate", Hand);
                t.land(a);
                t.pt(c, 3, 3);
            }
        }
        "Hidden Herd" => {
            let c = t.add(db, A, n, Battlefield);
            t.phase(B, Step::Main1);
            let y = t.add(db, B, BEAR, Hand);
            t.cast(y);
            assert!(!t.g.characteristics(c).types.has(CardType::Creature));
            if n == "Hidden Guerrillas" {
                let a = t.add(db, B, MEM, Hand);
                t.cast(a);
                t.pt(c, 5, 3);
                t.has(c, "Trample");
            } else if n == "Hidden Spider" {
                let a = t.add(db, B, DRAKE, Hand);
                t.cast(a);
                t.pt(c, 3, 5);
                t.has(c, "Reach");
            } else {
                let a = t.add(db, B, "Dimir Guildgate", Hand);
                t.land(a);
                t.pt(c, 3, 3);
            }
        }
        "Hidden Spider" => {
            let c = t.add(db, A, n, Battlefield);
            t.phase(B, Step::Main1);
            let y = t.add(db, B, BEAR, Hand);
            t.cast(y);
            assert!(!t.g.characteristics(c).types.has(CardType::Creature));
            if n == "Hidden Guerrillas" {
                let a = t.add(db, B, MEM, Hand);
                t.cast(a);
                t.pt(c, 5, 3);
                t.has(c, "Trample");
            } else if n == "Hidden Spider" {
                let a = t.add(db, B, DRAKE, Hand);
                t.cast(a);
                t.pt(c, 3, 5);
                t.has(c, "Reach");
            } else {
                let a = t.add(db, B, "Dimir Guildgate", Hand);
                t.land(a);
                t.pt(c, 3, 3);
            }
        }
        "Horrid Shadowspinner" => {
            let c = t.add(db, A, n, Battlefield);
            t.hit(c);
            t.life(42, 38);
            t.hands(0, 0);
            assert_eq!(t.lib(A), 28);
            assert_eq!(t.g.player(A).graveyard.len(), 2);
        }
        "Host of the Hereafter" => {
            let x = t.add(db, A, BEAR, Battlefield);
            t.aim = O(x);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.ctr(c, 2);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            t.ctr(x, 2);
            t.pt(x, 4, 4);
        }
        "Hylda of the Icy Crown" => {
            for k in 0..3 {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                let y = t.add(db, B, BAL, Battlefield);
                t.count = Some(k);
                let z = t.add(db, A, "Goldmeadow Harrier", Battlefield);
                t.aim = O(y);
                let a=t.legal(z).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().any(|&v|v==O(y)))).unwrap();
                t.run(a);
                t.tap(y, true);
                match k {
                    0 => {
                        t.token("Elemental", 4, 4);
                    }
                    1 => t.ctr(c, 1),
                    _ => t.hands(1, 0),
                }
            }
        }
        "Imodane, the Pyrohammer" => {
            let c = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            let sh = t.add(db, A, SH, Hand);
            t.spell(sh, P(B));
            t.life(40, 38);
            let z = t.add(db, A, SH, Hand);
            t.spell(z, O(y));
            t.life(40, 36);
        }
        "Imoen, Mystic Trickster" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, "Aarakocra Sneak", Hand);
            t.cast(x);
            let v = t.hand(A);
            t.end();
            t.hands(v + 1, 0);
        }
        "Impending Disaster" => {
            let c = t.add(db, A, n, Battlefield);
            t.up();
            t.zone(c, Graveyard);
            assert!(t.g.battlefield.is_empty());
        }
        "Inchblade Companion" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            t.equip(c, x);
            t.pt(x, 3, 3);
            assert_eq!(t.count(&t.g.battlefield, n), 2);
            let v = t.add(db, A, V, Battlefield);
            t.equip(c, v);
            assert_eq!(t.count(&t.g.battlefield, n), 2);
        }
        "Interceptor, Shadow's Hound" => {
            let v = t.add(db, A, n, Graveyard);
            let x = t.add(db, A, "Jenova, Ancient Calamity", Battlefield);
            t.attack(x);
            let z = t.zone(v, Battlefield);
            t.tap(z, true);
            t.has(z, "Menace");
        }
        "Invisible Woman" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            let sh = t.add(db, A, SH, Hand);
            t.spell(sh, P(B));
            t.aim = O(x);
            t.attack(x);
            let w = t.token("Wall", 0, 3);
            t.has(w, "Defender");
            t.has(w, "Reach");
            t.pt(x, 5, 2);
            assert!(!t.blocks(x, y));
        }
        "Iridescent Drake" => {
            let x = t.add(db, B, "Holy Strength", Graveyard);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let y = t.zone(x, Battlefield);
            assert_eq!(t.g.obj(y).attached_to, Some(c));
            t.pt(c, 3, 4);
            t.has(c, "Flying");
        }
        "Iroh, Tea Master" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let z = t.tokens("Food", 1)[0];
            t.aim = O(z);
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.g.obj(z).controller, B);
            t.token("Ally", 2, 2);
        }
        "Iron Man, Master of Machines" => {
            let c = t.add(db, A, n, Battlefield);
            t.pt(c, 1, 4);
            let x = t.add(db, A, MEM, Hand);
            t.cast(x);
            t.pt(c, 2, 4);
            t.hit(c);
            t.hands(1, 0);
            t.next();
            t.hit(c);
            t.hands(2, 1);
        }
        "Iron Man, Titan of Innovation" => {
            t.add(db, A, AX, Library);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.attack(c);
            t.tokens("Treasure", 0);
            let a = t.find(A, AX);
            t.tap(a, true);
        }
        "Isareth the Awakener" => {
            let c = t.add(db, A, n, Battlefield);
            t.count = Some(2);
            let x = t.add(db, A, BEAR, Graveyard);
            t.attack(c);
            let x = t.zone(x, Battlefield);
            t.ctr(x, 1);
            t.phase(A, Step::Main2);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.zone(x, Exile);
        }
        "Iymrith, Desert Doom" => {
            for amt in [0, 3] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                for _ in 0..amt {
                    t.add(db, A, I, Hand);
                }
                t.hit(c);
                t.hands((amt + 1).max(3), 0);
            }
        }
        "Jackdaw Savior" => {
            let x = t.add(db, A, BEAR, Graveyard);
            let c = t.add(db, A, n, Battlefield);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            t.zone(x, Battlefield);
        }
        "Jasconian Isle" => {
            for pay in [true, false] {
                let mut t = t.clone();
                t.yes = pay;
                if n == "Jasconian Isle" {
                    let c = t.add(db, A, n, Hand);
                    t.land(c);
                } else {
                    let c = t.add(db, A, n, Battlefield);
                    t.attack(c);
                }
                let c = t.find(A, n);
                t.tap(c, true);
                t.up();
                t.tap(c, !pay);
            }
        }
        "Jenova, Ancient Calamity" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let c = t.add(db, A, n, Battlefield);
            t.aim = O(x);
            t.phase(A, Step::BeginCombat);
            t.pt(x, 3, 3);
            assert!(t.kind(x, "Mutant"));
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.hands(3, 0);
        }
        "Jo Grant" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, MEM, Hand);
            t.act(a);
            t.zone(a, Graveyard);
            t.ctr(c, 1);
            t.hands(1, 0);
        }
        "Jocasta, Automaton Avenger" => {
            let v = t.add(db, A, n, Graveyard);
            let a =
                t.g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
            t.cast(a);
            t.next();
            let c = t.find(A, "Isamaru, Hound of Konda");
            t.attack(c);
            let x = t.zone(v, Battlefield);
            t.tap(x, true);
            t.phase(A, Step::Main2);
            t.ctr(x, 1);
        }
        "Jodah, the Unifier" => {
            let c = t.add(db, A, n, Battlefield);
            t.pt(c, 6, 6);
            let x = t.add(db, A, "Jenova, Ancient Calamity", Library);
            t.add(db, A, I, Library);
            let z = t.add(db, A, "The Goose Mother", Hand);
            t.cast_x(z, 3);
            t.find(A, "Jenova, Ancient Calamity");
            t.pt(c, 8, 8);
        }
        "Jokulmorder" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.tap(c, true);
            assert_eq!(t.g.player(A).graveyard.len(), 5);
            t.next();
            t.tap(c, true);
            let x = t.add(db, A, I, Hand);
            t.land(x);
            t.tap(c, false);
        }
        "Jolrael, Voice of Zhalfir" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.find(A, I);
            t.add(db, A, BEAR, Hand);
            t.add(db, A, MEM, Hand);
            t.aim = O(x);
            t.attack(x);
            t.pt(x, 2, 2);
            t.has(x, "Flying");
            t.has(x, "Haste");
            t.phase(A, Step::Main2);
            t.hands(3, 0);
        }
        "Jor Kadeen, First Goldwarden" => {
            for amt in 0..=2 {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                for _ in 0..amt {
                    let x = t.add(db, A, BEAR, Battlefield);
                    let a = t.add(db, A, AX, Battlefield);
                    t.equip(a, x);
                }
                t.attack(c);
                t.pt(c, 2 + amt, 2 + amt);
                t.hands(usize::from(amt == 2), 0);
            }
        }
        "K't'inga-Class Battle Cruiser" => {
            let x = t.add(db, A, "Elvish Warrior", Battlefield);
            t.aim = O(x);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.has(x, "Flying");
            t.phase(B, Step::Main1);
            assert!(!t.kw(x, "Flying"));
            t.phase(A, Step::Main1);
            t.add(db, A, BAL, Battlefield);
            t.act(c);
            if !t.kw(c, "Flying") {
                t.act(c);
            }
            t.has(c, "Flying");
            t.aim = O(x);
            t.attack(c);
            t.has(x, "Flying");
        }
        "Ka-Zar of the Savage Land" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let x = t.token("Cat", 2, 2);
            let z = t.add(db, A, F, Library);
            assert!(t.can(z));
            t.land(z);
            t.pt(x, 3, 3);
        }
        "Kappa Cannoneer" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.ctr(c, 1);
            t.next();
            let y = t.add(db, B, BAL, Battlefield);
            let x = t.add(db, A, MEM, Hand);
            t.cast(x);
            t.ctr(c, 2);
            t.attack(c);
            assert!(!t.blocks(c, y));
        }
        "Kaya's Ghostform" => {
            for kill in ["Murder", "Swords to Plowshares"] {
                let mut t = t.clone();
                let x = t.add(db, A, BEAR, Battlefield);
                let c = t.add(db, A, n, Hand);
                t.spell(c, O(x));
                let k = t.add(db, A, kill, Hand);
                t.spell(k, O(x));
                t.still(t.find(A, BEAR));
                assert_ne!(x, t.find(A, BEAR));
            }
        }
        "Kes, Evolving Telepath" => {
            for _ in 0..40 {
                t.add(db, A, I, Library);
            }
            let c = t.add(db, A, n, Battlefield);
            for j in 1..=9 {
                let old = t.lib(A);
                t.end();
                assert_eq!(t.lib(A), old - j);
                if j < 9 {
                    t.ctr(c, j as i32);
                    t.next();
                }
            }
            t.zone(c, Graveyard);
        }
        "Kianne, Corrupted Memory" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, MEM, Hand);
            let y = t.add(db, A, AX, Hand);
            t.phase(A, Step::BeginCombat);
            assert!(!t.can(x) && t.can(y));
            let cyc = t.add(db, A, "Street Wraith", Hand);
            t.act(cyc);
            t.pt(c, 3, 3);
            assert!(t.can(x) && !t.can(y));
        }
        "Klement, Novice Acolyte" => {
            let x = t.add(db, A, BEAR, Hand);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.cast(x);
            t.pt(t.find(A, BEAR), 3, 3);
            for (code, land, power, toughness) in [
                ("W", W, 3, 3),
                ("U", I, 3, 4),
                ("B", S, 3, 3),
                ("R", R, 2, 3),
                ("G", F, 4, 4),
            ] {
                let mut h = t.clone();
                h.add(db, A, land, Hand);
                if code == "U" {
                    for k in [BEAR, MEM, DRAKE, SH] {
                        h.add(db, A, k, Library);
                    }
                    h.prefer = DRAKE;
                }
                let before = h.lib(A);
                h.act(c);
                h.dead(A, land);
                let face = mtgb_sa::specialized(&h.g.obj(c).card.name).unwrap();
                assert_eq!(face.base, n);
                assert_eq!(face.state, format!("Specialize{code}"));
                assert!(face.zh.chars().any(|c| ('一'..='龥').contains(&c)));
                h.pt(c, power, toughness);
                match code {
                    "W" => {
                        h.has(c, "Lifelink");
                        let card = h.add(db, A, MEM, Hand);
                        h.cast(card);
                        let first = h.find(A, MEM);
                        h.ctr(first, 1);
                        h.has(first, "Lifelink");
                        let card = h.add(db, A, DRAKE, Hand);
                        h.cast(card);
                        let second = h.find(A, DRAKE);
                        h.ctr(second, 0);
                        assert!(!h.kw(second, "Lifelink"));
                    }
                    "U" => {
                        h.has(c, "Vigilance");
                        h.hands(1, 0);
                        h.held(A, DRAKE);
                        assert_eq!(h.lib(A), before - 1);
                        for k in [BEAR, MEM, SH] {
                            assert_eq!(h.count(&h.g.player(A).library, k), 1);
                        }
                        assert!(h
                            .events
                            .iter()
                            .any(|ev| matches!(ev, Event::Shuffled { player: A })));
                    }
                    "B" => {
                        for z in h.tokens("Zombie", 2) {
                            h.pt(z, 2, 2);
                        }
                    }
                    "R" => {
                        h.has(c, "DoubleStrike");
                        let shock = h.add(db, A, SH, Hand);
                        h.aim = P(B);
                        h.spell(shock, O(c));
                        assert_eq!(h.g.obj(c).damage, 2);
                        h.life(40, 38);
                    }
                    "G" => {
                        h.tokens("Ox", 0);
                        let kill = h.add(db, A, "Murder", Hand);
                        h.spell(kill, O(c));
                        h.zone(c, Graveyard);
                        h.token("Ox", 4, 4);
                    }
                    _ => unreachable!(),
                }
            }
        }
        "Knight of the Mists" => {
            for pay in [true, false] {
                let mut t = t.clone();
                t.yes = pay;
                let y = t.add(db, B, "White Knight", Battlefield);
                t.aim = O(y);
                let c = t.add(db, A, n, Hand);
                t.cast(c);
                if pay {
                    t.still(y)
                } else {
                    t.zone(y, Graveyard);
                }
            }
        }
        "Koth, the Geomancer" => {
            for land in [F, R] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                let x = t.add(db, A, land, Hand);
                t.land(x);
                t.life(40, 39);
                assert_eq!(t.g.player(A).pool.total(), u32::from(land == R));
            }
        }
        "Krovikan Vampire" => {
            let c = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, V, Battlefield);
            t.attack(c);
            assert!(t.blocks(c, y));
            t.run(Action::DeclareBlockers {
                blocks: vec![(y, c)],
            });
            t.end();
            t.find(A, V);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            t.dead(B, V);
        }
        "Kumena's Awakening" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.up();
            t.hands(1, 1);
        }
        "Kutzil, Malamet Exemplar" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            let z = t.add(db, B, SH, Hand);
            let _ = z;
            let l = t.add(db, A, G, Hand);
            t.spell(l, O(x));
            t.hit(x);
            t.hands(1, 1);
            t.next();
            t.hit(x);
            t.hands(2, 2);
        }
        "Lattice-Blade Mantis" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.ctr(c, 2);
            t.next();
            for j in (0..2).rev() {
                t.attack(c);
                t.ctr(c, j);
                t.tap(c, false);
                t.pt(c, 5, 4);
                t.next();
                t.pt(c, 4, 3);
            }
            t.attack(c);
            t.tap(c, true);
            t.pt(c, 4, 3);
        }
        "Legion Loyalist" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let x = t.add(db, A, BEAR, Battlefield);
            let y = t.add(db, A, BEAR, Battlefield);
            t.group(&[c, x, y]);
            for z in [c, x, y] {
                t.has(z, "FirstStrike");
                t.has(z, "Trample");
            }
        }
        "Legion Reconsecrator" => {
            let q = t.add(db, B, BEAR, Graveyard);
            let c = t.add(db, A, n, Battlefield);
            t.attack(c);
            t.zone(q, Exile);
            t.dead(A, BEAR);
            t.phase(A, Step::Main2);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            let v = t.find(A, BEAR);
            assert!(t.kind(v, "Skeleton"));
            t.pt(v, 3, 1);
        }
        "Leovold, Emissary of Trest" => {
            let c = t.add(db, A, n, Battlefield);
            t.phase(B, Step::Main1);
            let x = t.add(db, B, SH, Hand);
            t.spell(x, P(A));
            t.hands(1, 1);
            let y = t.add(db, B, "Divination", Hand);
            t.cast(y);
            t.hands(1, 1);
        }
        "Lich's Relic" => {
            let y = t.add(db, B, BAL, Battlefield);
            t.aim = O(y);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.zone(y, Graveyard);
            let x = t.add(db, A, BEAR, Battlefield);
            t.equip(c, x);
            t.pt(x, 4, 3);
        }
        "Life of the Party" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let y = t.find(B, n);
            assert!(t.g.obj(y).token);
            t.attack(c);
            t.pt(c, 2, 1);
            t.has(c, "FirstStrike");
        }
        "Liliana's Scrounger" => {
            let x = t.add(db, A, "Liliana Vess", Hand);
            t.cast(x);
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.end();
            t.ctr(t.find(A, "Liliana Vess"), 6);
        }
        "Llawan, Cephalid Empress" => {
            let x = t.add(db, B, DRAKE, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let z = t.zone(x, Hand);
            t.still(y);
            t.phase(B, Step::Main1);
            assert!(!t.can(z));
        }
        "Locked in the Cemetery" => {
            for amt in [4, 5] {
                let mut t = t.clone();
                for _ in 0..amt {
                    t.add(db, A, BEAR, Graveyard);
                }
                let y = t.add(db, B, BAL, Battlefield);
                let c = t.add(db, A, n, Hand);
                t.spell(c, O(y));
                t.tap(y, amt == 5);
                t.phase(B, Step::Main1);
                t.tap(y, amt == 5);
            }
        }
        "Lothlórien Blade" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let y = t.add(db, B, V, Battlefield);
            let c = t.add(db, A, n, Battlefield);
            t.equip(c, x);
            t.aim = O(y);
            t.attack(x);
            t.zone(y, Graveyard);
        }
        "Lurking Spinecrawler" => {
            let y = t.add(db, B, BAL, Battlefield);
            let x = t.add(db, A, BEAR, Hand);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.free(x);
            t.zone(y, Graveyard);
            t.life(42, 38);
        }
        "Madame Null, Power Broker" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Hand);
            t.cast(x);
            t.life(38, 40);
            t.pt(t.find(A, BEAR), 4, 4);
            t.has(c, "Deathtouch");
        }
        "Madame Web, Clairvoyant" => {
            let c = t.add(db, A, n, Battlefield);
            for (name, can) in [(BEAR, false), ("Giant Spider", true), (SH, true)] {
                let z = t.add(db, A, name, Library);
                assert_eq!(t.can(z), can);
            }
            t.attack(c);
            t.dead(A, SH);
        }
        "Magitek Scythe" => {
            let x = t.add(db, A, BEAR, Battlefield);
            t.aim = O(x);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            assert_eq!(t.g.obj(c).attached_to, Some(x));
            t.has(x, "FirstStrike");
            t.pt(x, 4, 3);
            t.phase(B, Step::Main1);
            assert!(!t.kw(x, "FirstStrike"));
            t.phase(A, Step::Main1);
            let z = t.add(db, A, MEM, Battlefield);
            t.equip(c, z);
            t.pt(x, 2, 2);
            t.pt(z, 3, 2);
        }
        "Magmakin Artillerist" => {
            let c = t.add(db, A, n, Battlefield);
            let cyc = t.add(db, A, "Street Wraith", Hand);
            t.act(cyc);
            t.life(38, 39);
            let x = t.add(db, A, n, Hand);
            t.act(x);
            t.life(38, 37);
            t.hands(2, 0);
        }
        "Mardu Siegebreaker" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let e = t.zone(x, Exile);
            t.attack(c);
            let z = t.token("Bear", 2, 2);
            t.tap(z, true);
            t.end();
            t.tokens("Bear", 0);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            t.zone(e, Battlefield);
        }
        "Mardu Thunderkite" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.has(x, "Menace");
            t.next();
            t.has(x, "Menace");
            t.attack(c);
            t.token("Warrior", 1, 1);
        }
        "Matterbending Mage" => {
            let y = t.add(db, B, BAL, Battlefield);
            let y = t.add(db, B, BEAR, Battlefield);
            t.aim = O(y);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.zone(y, Hand);
            t.next();
            let y = t.find(B, BAL);
            let x = t.add(db, A, "Hangarback Walker", Hand);
            t.cast_x(x, 1);
            t.attack(c);
            assert!(!t.blocks(c, y));
        }
        "Mazzy, Truesword Paladin" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            let h = t.add(db, A, "Holy Strength", Hand);
            t.spell(h, O(x));
            let y = t.find(A, "Holy Strength");
            t.attack(x);
            t.pt(x, 5, 4);
            t.has(x, "Trample");
            t.phase(A, Step::Main2);
            let k = t.add(db, A, "Disenchant", Hand);
            t.spell(k, O(y));
            let z = t.last(y);
            t.check(z, Exile);
            assert!(t.can(z));
        }
        "Melek, Izzet Paragon" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, SH, Library);
            let a=t.legal(x).into_iter().find(|a|matches!(a,Action::Cast{choices,..} if choices.targets.iter().flatten().any(|v|*v==P(B)))).unwrap();
            t.run(a);
            t.life(40, 36);
        }
        "Mind Raker" => {
            let y = t.add(db, B, BEAR, Exile);
            let a = t.add(db, B, BAL, Hand);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.zone(y, Graveyard);
            t.zone(a, Graveyard);
        }
        "Mind Whip" => {
            for pay in [true, false] {
                let mut t = t.clone();
                t.yes = pay;
                let y = t.add(db, B, BAL, Battlefield);
                let c = t.add(db, A, n, Hand);
                t.spell(c, O(y));
                t.phase(B, Step::Upkeep);
                t.tap(y, !pay);
                t.life(40, if pay { 40 } else { 38 });
            }
        }
        "Mindsplice Apparatus" => {
            let c = t.add(db, A, n, Battlefield);
            t.up();
            t.ctr(c, 1);
            t.phase(A, Step::Main1);
            let x = t.add(db, A, "Divination", Hand);
            t.cast(x);
            assert_eq!(
                t.g.battlefield
                    .iter()
                    .filter(|&&x| t.g.obj(x).tapped)
                    .count(),
                2
            );
        }
        "Mindstab Thrull" => {
            let c = t.add(db, A, n, Battlefield);
            for _ in 0..4 {
                t.add(db, B, I, Hand);
            }
            t.hit(c);
            t.hands(0, 1);
            t.zone(c, Graveyard);
            t.life(40, 40);
        }
        "Minion of the Mighty" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Shivan Dragon", Hand);
            let z = t.add(db, A, "Craw Wurm", Battlefield);
            t.group(&[c, z]);
            t.tap(t.find(A, "Shivan Dragon"), true);
            t.hands(0, 0);
        }
        "Mirror March" => {
            let c = t.add(db, A, n, Battlefield);
            for _ in 0..5 {
                let x = t.add(db, A, BEAR, Hand);
                t.add(db, A, F, Battlefield);
                t.cast(x);
            }
            let v: Vec<_> =
                t.g.battlefield
                    .iter()
                    .copied()
                    .filter(|&x| t.g.obj(x).token)
                    .collect();
            assert!(!v.is_empty());
            for &x in &v {
                t.has(x, "Haste");
            }
            t.end();
            t.tokens("Bear", 0);
        }
        "Mirrorwing Dragon" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            let z = t.add(db, A, BAL, Battlefield);
            let l = t.add(db, A, G, Hand);
            t.spell(l, O(c));
            t.pt(x, 5, 5);
            t.pt(z, 7, 7);
        }
        "Mistford River Turtle" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            t.aim = O(x);
            t.group(&[c, x]);
            assert!(!t.blocks(x, y));
            assert!(t
                .g
                .clone()
                .submit(
                    B,
                    Action::DeclareBlockers {
                        blocks: vec![(y, c)]
                    }
                )
                .is_ok());
        }
        "Mob Mentality" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let y = t.add(db, A, BEAR, Battlefield);
            let c = t.add(db, A, n, Hand);
            t.spell(c, O(x));
            t.group(&[x, y]);
            t.pt(x, 4, 2);
            t.has(x, "Trample");
            t.phase(B, Step::Main1);
            t.pt(x, 2, 2);
        }
        "Moira Brown, Guide Author" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let z = t.tokens("Book", 1)[0];
            let x = t.add(db, A, BEAR, Battlefield);
            t.equip(z, x);
            t.pt(x, 2, 2);
            t.aim = O(c);
            t.attack(x);
            t.ctr(c, 1);
            t.pt(x, 3, 3);
        }
        "Molten Echoes" => {
            t.prefer = "Bear";
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let x = t.add(db, A, BEAR, Hand);
            t.cast(x);
            let z = t.token("Bear", 2, 2);
            t.has(z, "Haste");
            t.end();
            t.tokens("Bear", 0);
            t.find(A, BEAR);
        }
        "Mournwillow" => {
            for multi in [false, true] {
                let mut t = t.clone();
                if multi {
                    for name in [MEM, SH, F] {
                        t.add(db, A, name, Graveyard);
                    }
                }
                let y = t.add(db, B, BEAR, Battlefield);
                let entry = t.add(db, A, n, Hand);
                t.cast(entry);
                let c = t.find(A, n);
                t.attack(c);
                assert_eq!(t.blocks(c, y), !multi);
            }
        }
        "Necrosquito" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.pt(c, 2, 2);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.pt(c, 3, 3);
            t.ctr(c, 3);
            t.has(c, "Flying");
        }
        "Necrosynthesis" => {
            t.add(db, A, S, Battlefield);
            t.add(db, A, S, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            let c = t.add(db, A, n, Hand);
            t.spell(c, O(x));
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(y));
            t.pt(x, 3, 3);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.hands(1, 0);
            assert_eq!(t.lib(A), 29);
        }
        "Necrotic Plague" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            let c = t.add(db, A, n, Hand);
            t.spell(c, O(x));
            t.up();
            t.zone(x, Graveyard);
            let z = t.find(A, n);
            assert_eq!(t.g.obj(z).attached_to, Some(y));
        }
        "Nelly Borca, Impulsive Accuser" => {
            let c = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            t.aim = O(y);
            t.attack(c);
            t.tap(c, false);
            t.has(y, "Menace");
            assert!(!t.blocks(c, y));
            t.until(|g| g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            assert!(t
                .g
                .clone()
                .submit(
                    B,
                    Action::DeclareAttackers {
                        attackers: vec![(y, P(A))]
                    }
                )
                .is_err());
            t.run(Action::DeclareAttackers {
                attackers: vec![(y, P(C))],
            });
            t.phase(B, Step::Main2);
            t.hands(1, 2);
            assert_eq!(t.g.player(C).life, 36);
        }
        "Nettling Nuisance" => {
            let c = t.add(db, A, n, Battlefield);
            t.hit(c);
            let z =
                t.g.battlefield
                    .iter()
                    .copied()
                    .find(|&z| t.kind(z, "Pirate") && t.g.obj(z).controller == B)
                    .unwrap();
            t.pt(z, 4, 2);
            assert!(t.g.obj(z).token);
        }
        "Network Marauder" => {
            let x = t.add(db, A, MEM, Hand);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.cast(x);
            t.pt(t.find(A, MEM), 2, 2);
        }
        "Niambi, Beloved Protector" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let x = t.find(A, BEAR);
            for _ in 0..2 {
                let l = t.add(db, A, G, Hand);
                t.spell(l, O(x));
                t.hands(1, 0);
            }
        }
        "Nimbus Champion" => {
            t.add(db, A, "Elvish Warrior", Battlefield);
            let c = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, V, Battlefield);
            t.aim = O(y);
            t.attack(c);
            t.zone(y, Hand);
        }
        "Nissa's Zendikon" => {
            let c = t.add(db, A, n, Hand);
            let x = t.find(A, F);
            t.spell(c, O(x));
            t.pt(x, 4, 4);
            t.has(x, "Reach");
            t.has(x, "Haste");
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.held(A, F);
        }
        "Noosegraf Mob" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.ctr(c, 5);
            let sh = t.add(db, A, SH, Hand);
            t.spell(sh, P(B));
            t.ctr(c, 4);
            t.token("Zombie", 2, 2);
            t.phase(B, Step::Main1);
            let a = t.add(db, B, MEM, Hand);
            t.cast(a);
            t.ctr(c, 3);
            t.tokens("Zombie", 2);
        }
        "Norika Yamazaki, the Poet" => {
            let c = t.add(db, A, n, Battlefield);
            let y = t.add(db, A, "Holy Strength", Graveyard);
            t.attack(c);
            t.phase(A, Step::Main2);
            assert!(t.can(y));
            t.free(y);
            t.find(A, "Holy Strength");
        }
        "Nowhere to Run" => {
            let y = t.add(db, B, "Gladecover Scout", Battlefield);
            t.aim = O(y);
            let x = t.add(db, B, BAL, Battlefield);
            t.aim = O(x);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.pt(x, 1, 1);
            let s = t.add(db, A, SH, Hand);
            t.spell(s, O(y));
            t.zone(y, Graveyard);
            t.phase(B, Step::Main1);
            t.pt(x, 4, 4);
        }
        "Numa, Joraga Chieftain" => {
            let c = t.add(db, A, n, Battlefield);
            t.count = Some(2);
            let x = t.add(db, A, "Elvish Warrior", Battlefield);
            t.aim = O(x);
            t.phase(A, Step::BeginCombat);
            t.ctr(x, 2);
        }
        "Numot, the Devastator" => {
            let c = t.add(db, A, n, Battlefield);
            t.all = true;
            t.hit(c);
            assert_eq!(t.g.battlefield.len(), 28);
        }
        "Nyota Uhura, Communications" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.phase(B, Step::Main1);
            let a = t.add(db, B, BEAR, Hand);
            t.cast(a);
            t.hands(0, 1);
            let a = t.add(db, B, MEM, Hand);
            t.cast(a);
            t.hands(1, 1);
        }
        "Nyssa of Traken" => {
            let c = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            let z = t.add(db, A, MEM, Battlefield);
            t.aim = O(y);
            t.attack(c);
            t.zone(z, Graveyard);
            t.tap(y, true);
            t.hands(1, 0);
        }
        "Oath of Kaya" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.life(43, 37);
            let x = t.add(db, A, "Liliana Vess", Hand);
            t.cast(x);
            let v = t.find(A, "Liliana Vess");
            let y = t.add(db, B, BAL, Battlefield);
            t.until(|g| g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.run(Action::DeclareAttackers {
                attackers: vec![(y, O(v))],
            });
            t.life(45, 35);
        }
        "Oath of Nissa" => {
            t.add(db, A, BEAR, Library);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.held(A, BEAR);
            assert_eq!(t.lib(A), 30);
        }
        "Obscura Polymorphist" => {
            let y = t.add(db, B, BAL, Battlefield);
            let v = t.add(db, B, BEAR, Library);
            t.aim = O(y);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.zone(y, Exile);
            t.zone(v, Hand);
        }
        "Ogre-Head Helm" => {
            for equip in [false, true] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                t.add(db, A, F, Hand);
                if equip {
                    let x = t.add(db, A, BEAR, Battlefield);
                    t.equip(c, x);
                    t.pt(x, 4, 4);
                    t.hit(x);
                } else {
                    t.hit(c);
                }
                t.zone(c, Graveyard);
                t.hands(3, 0);
                t.dead(A, F);
            }
        }
        "Opal Archangel" => {
            let c = t.add(db, A, n, Battlefield);
            t.phase(B, Step::Main1);
            let a = t.add(db, B, BEAR, Hand);
            t.cast(a);
            t.has(c, "Flying");
            if t.pow(c) == 5 {
                t.pt(c, 5, 5);
                t.has(c, "Vigilance")
            } else {
                t.pt(c, 3, 4);
            }
        }
        "Opal Guardian" => {
            let c = t.add(db, A, n, Battlefield);
            t.phase(B, Step::Main1);
            let a = t.add(db, B, BEAR, Hand);
            t.cast(a);
            t.has(c, "Flying");
            if t.pow(c) == 5 {
                t.pt(c, 5, 5);
                t.has(c, "Vigilance")
            } else {
                t.pt(c, 3, 4);
            }
        }
        "Paladin Elizabeth Taggerdy" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            let y = t.add(db, A, BEAR, Battlefield);
            t.add(db, A, V, Hand);
            t.group(&[c, x, y]);
            t.hands(1, 0);
            t.tap(t.find(A, V), true);
        }
        "Paradox Zone" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            for j in [2, 4] {
                t.end();
                t.ctr(c, j);
                assert!(t
                    .tokens("Fractal", if j == 2 { 1 } else { 2 })
                    .iter()
                    .any(|&z| t.pow(z) == j));
                t.next();
            }
        }
        "Passenger Ferry" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            let z = t.add(db, A, BAL, Battlefield);
            let c = t.add(db, A, n, Battlefield);
            t.act(c);
            let x = if t.g.obj(z).tapped { x } else { z };
            t.aim = O(x);
            t.group(&[x, c]);
            assert!(!t.blocks(x, y));
        }
        "Patchwork Beastie" => {
            let c = t.add(db, A, n, Battlefield);
            t.add(db, A, MEM, Graveyard);
            t.add(db, A, F, Graveyard);
            t.add(db, A, SH, Graveyard);
            t.up();
            assert_eq!(t.lib(A), 29);
            t.attack(c);
        }
        "Perimeter Enforcer" => {
            let c = t.add(db, A, n, Battlefield);
            let z = t.add(db, A, "Projektor Inspector", Hand);
            t.cast(z);
            t.pt(c, 2, 2);
            t.phase(B, Step::Main1);
            t.pt(c, 1, 1);
        }
        "Phantom Nishoba" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.ctr(c, 7);
            let x = t.add(db, A, SH, Hand);
            t.spell(x, O(c));
            t.ctr(c, 6);
            t.next();
            t.hit(c);
            t.life(46, 34);
        }
        "Phase Dolphin" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            t.aim = O(x);
            t.group(&[c, x]);
            assert!(!t.blocks(x, y));
            assert!(t
                .g
                .clone()
                .submit(
                    B,
                    Action::DeclareBlockers {
                        blocks: vec![(y, c)]
                    }
                )
                .is_ok());
        }
        "Phyrexian Harvester" => {
            let c = t.add(db, A, n, Battlefield);
            t.add(db, A, V, Library);
            t.add(db, A, MEM, Library);
            let x = t.add(db, A, SH, Hand);
            t.spell(x, O(c));
            t.hands(2, 0);
            t.end();
            t.hands(0, 0);
            t.dead(A, V);
            t.dead(A, MEM);
        }
        "Pia Nalaar, Consul of Revival" => {
            let c = t.add(db, A, n, Battlefield);
            let z = t.add(db, A, "Rocco, Street Chef", Battlefield);
            t.add(db, A, MEM, Library);
            t.end();
            t.next();
            let x = t.g.player(A).exile[0];
            t.aim = O(z);
            t.free(x);
            let y = t.token("Thopter", 1, 1);
            t.has(y, "Haste");
            t.has(y, "Flying");
        }
        "Pillar Tombs of Aku" => {
            for has in [false, true] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                if has {
                    t.add(db, B, BEAR, Battlefield);
                }
                t.phase(B, Step::Upkeep);
                if has {
                    t.dead(B, BEAR);
                    t.life(40, 40);
                    t.still(c)
                } else {
                    t.life(40, 35);
                    t.zone(c, Graveyard);
                }
            }
        }
        "Pit Keeper" => {
            for amt in [3, 4] {
                let mut t = t.clone();
                for _ in 0..amt {
                    t.add(db, A, BEAR, Graveyard);
                }
                let entry = t.add(db, A, n, Hand);
                t.cast(entry);
                let c = t.find(A, n);
                t.hands(usize::from(amt == 4), 0);
            }
        }
        "Plaguecrafter" => {
            for has in [false, true] {
                let mut t = t.clone();
                let z = t.add(db, B, V, Hand);
                if has {
                    t.add(db, B, BEAR, Battlefield);
                }
                let c = t.add(db, A, n, Hand);
                t.cast(c);
                t.dead(A, n);
                if has {
                    t.dead(B, BEAR);
                    t.check(z, Hand);
                } else {
                    t.zone(z, Graveyard);
                }
            }
        }
        "Possessed Skaab" => {
            for name in [SH, BEAR, "Divination"] {
                let mut t = t.clone();
                let a = t.add(db, A, name, Graveyard);
                let entry = t.add(db, A, n, Hand);
                t.cast(entry);
                let c = t.find(A, n);
                t.zone(a, Hand);
                let k = t.add(db, A, "Murder", Hand);
                t.spell(k, O(c));
                t.zone(c, Exile);
            }
        }
        "Pride of the Road" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.aim = O(x);
            for j in 1..=3 {
                let sh = t.add(db, A, SH, Hand);
                t.spell(sh, P(B));
                t.phase(A, Step::BeginCombat);
                assert_eq!(t.kw(x, "DoubleStrike"), j == 3);
                t.next();
            }
        }
        "Printlifter Ooze" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let c = t.add(db, A, n, Hand);
            t.flip(c);
            let z = t.token("Ooze", 2, 2);
            t.has(z, "Trample");
            t.ctr(z, 2);
        }
        "Prismari Apprentice" => {
            for card in [SH, "Lava Axe"] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                let y = t.add(db, B, BAL, Battlefield);
                let x = t.add(db, A, card, Hand);
                t.spell(x, P(B));
                t.ctr(c, i32::from(card != SH));
                t.attack(c);
                assert!(!t.blocks(c, y));
            }
        }
        "Private Eye" => {
            let x = t.add(db, A, "Projektor Inspector", Battlefield);
            let c = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            t.pt(x, 4, 3);
            t.aim = O(x);
            let cyc = t.add(db, A, "Street Wraith", Hand);
            t.act(cyc);
            let cyc = t.add(db, A, "Street Wraith", Hand);
            t.act(cyc);
            t.attack(x);
            assert!(!t.blocks(x, y));
        }
        "Private Research" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let c = t.add(db, A, n, Hand);
            t.spell(c, O(x));
            let c = t.find(A, n);
            t.up();
            t.ctr(c, 1);
            t.next();
            t.ctr(c, 2);
            let prev = t.hand(A);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.hands(prev + 2, 2);
        }
        "Projektor Inspector" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.hands(0, 0);
            assert_eq!(t.lib(A), 29);
            let x = t.add(db, A, "Private Eye", Hand);
            t.cast(x);
            t.hands(0, 0);
            assert_eq!(t.lib(A), 28);
        }
        "Prophet of the Scarab" => {
            for amt in [1, 3] {
                let mut t = t.clone();
                for _ in 0..amt {
                    t.add(db, A, ZOMBIE, Graveyard);
                }
                t.add(db, A, ZOMBIE, Battlefield);
                let entry = t.add(db, A, n, Hand);
                t.cast(entry);
                let c = t.find(A, n);
                t.hands(amt.max(2), 0);
                t.has(c, "Vigilance");
            }
        }
        "Prosper, Tome-Bound" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Library);
            t.end();
            let y = t.zone(x, Exile);
            t.next();
            t.free(y);
            t.find(A, BEAR);
            t.tokens("Treasure", 1);
        }
        "Prototype X-8" => {
            for _ in 0..3 {
                t.add(db, A, BEAR, Graveyard);
            }
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let x = t.add(db, A, BAL, Hand);
            t.cast(x);
            t.dead(A, BAL);
            let z = t.find(A, BAL);
            assert!(t.kind(z, "Robot"));
            assert!(t.g.characteristics(z).types.has(CardType::Artifact));
        }
        "Puresteel Paladin" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            t.add(db, A, MEM, Battlefield);
            t.add(db, A, MEM, Battlefield);
            let a = t.add(db, A, AX, Hand);
            t.cast(a);
            t.hands(1, 0);
            let x1 = t.find(A, AX);
            assert!(t.legal(x1).len() >= 2);
            t.equip(x1, x);
            t.pt(x, 4, 2);
        }
        "Pyrotechnic Performer" => {
            let c = t.add(db, A, n, Hand);
            let z = t.flip(c);
            t.life(40, 40 - t.pow(z));
        }
        "Quakefoot Cyclops" => {
            for cycle in [true, false] {
                let mut t = t.clone();
                let x = t.add(db, A, BEAR, Battlefield);
                let y = t.add(db, B, BAL, Battlefield);
                t.aim = O(y);
                let c = t.add(db, A, n, Hand);
                if cycle {
                    t.act(c);
                    t.hands(1, 0);
                } else {
                    t.cast(c);
                }
                t.attack(x);
                assert!(!t.blocks(x, y));
            }
        }
        "Quintessential Katana" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, "Ninja of the Deep Hours", Hand);
            t.cast(x);
            let z = t.find(A, "Ninja of the Deep Hours");
            assert_eq!(t.g.obj(c).attached_to, Some(z));
            t.pt(z, 3, 3);
            t.next();
            t.hit(z);
            t.tap(z, false);
            t.life(42, 37);
            t.phase(A, Step::Main2);
            let x = t.add(db, A, MEM, Battlefield);
            t.equip(c, x);
            t.pt(z, 2, 2);
            t.pt(x, 2, 2);
        }
        "Rammas Echor, Ancient Shield" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            let sh = t.add(db, A, SH, Hand);
            t.spell(sh, P(B));
            t.hands(0, 0);
            let sh = t.add(db, A, SH, Hand);
            t.spell(sh, P(B));
            t.hands(1, 0);
            let z = t.token("Wall", 0, 3);
            t.has(z, "Defender");
            t.attack(x);
            t.pt(x, 3, 3);
        }
        "Rampaging Aetherhood" => {
            t.count = Some(4);
            let c = t.add(db, A, n, Battlefield);
            t.up();
            t.pt(c, 8, 8);
            t.ctr(c, 4);
        }
        "Raphael, the Muscle" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let z = t.tokens("Mutagen", 1)[0];
            t.aim = O(x);
            t.act(z);
            t.pt(x, 3, 3);
            t.hit(x);
            t.life(40, 34);
        }
        "Razorfield Ripper" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            for j in 1..=3 {
                t.attack(c);
                t.pt(c, 3 + j, 3 + j);
                t.next();
            }
            let choices:Vec<_>=t.legal(c).into_iter().filter(|a|matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().any(|&v|v==O(x)))).collect();
            assert_eq!(choices.len(), 2);
            for (i, a) in choices.into_iter().enumerate() {
                let mut t = t.clone();
                t.run(a);
                assert_eq!(t.g.obj(c).attached_to, Some(x));
                t.attack(x);
                let v = if i == 0 { 6 } else { 3 };
                t.pt(x, v, v);
            }
        }
        "Reaper from the Abyss" => {
            for kill in [true, false] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                let x = t.add(db, A, BEAR, Battlefield);
                let y = t.add(db, B, BAL, Battlefield);
                t.aim = O(y);
                if kill {
                    let k = t.add(db, A, "Murder", Hand);
                    t.spell(k, O(x));
                }
                t.end();
                if kill {
                    t.zone(y, Graveyard);
                } else {
                    t.still(y);
                }
            }
        }
        "Redcap Gutter-Dweller" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.tokens("Rat", 2);
            t.add(db, A, BEAR, Library);
            t.up();
            t.ctr(c, 1);
            t.tokens("Rat", 1);
            let y = *t.g.player(A).exile.last().unwrap();
            t.phase(A, Step::Main1);
            assert!(t.can(y));
            t.free(y);
        }
        "Reflections of Littjara" => {
            t.prefer = "Bear";
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let x = t.add(db, A, BEAR, Hand);
            t.cast(x);
            t.token("Bear", 2, 2);
            assert_eq!(t.count(&t.g.battlefield, BEAR), 2);
        }
        "Renegade Krasis" => {
            let c = t.add(db, A, n, Battlefield);
            let z = t.add(db, A, "Experiment One", Battlefield);
            let l = t.add(db, A, BAL, Hand);
            t.cast(l);
            t.pt(c, 4, 3);
            t.pt(z, 3, 3);
        }
        "Renewed Solidarity" => {
            t.prefer = "Soldier";
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let x = t.add(db, A, "Raise the Alarm", Hand);
            t.cast(x);
            for v in t.tokens("Soldier", 2) {
                t.pt(v, 2, 1);
            }
            t.end();
            t.tokens("Soldier", 4);
        }
        "Rest in Peace" => {
            let a = t.add(db, A, MEM, Graveyard);
            let b = t.add(db, B, BEAR, Graveyard);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.zone(a, Exile);
            t.zone(b, Exile);
            let x = t.add(db, A, BEAR, Battlefield);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.zone(x, Exile);
        }
        "Rhovanion Rampager" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            t.prefer = BEAR;
            t.attack(c);
            t.pt(c, 5, 4);
            t.zone(x, Graveyard);
            t.phase(A, Step::Main2);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            let z = t.token("Army", 5, 5);
            assert!(t.kind(z, "Goblin"));
        }
        "Ria Ivor, Bane of Bladehold" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            t.aim = O(x);
            t.group(&[c, x]);
            t.pt(x, 3, 2);
            t.phase(A, Step::Main2);
            t.life(40, 40 - t.pow(c));
            t.tokens("Mite", 3);
        }
        "Rocco, Street Chef" => {
            let c = t.add(db, A, n, Battlefield);
            t.add(db, A, MEM, Library);
            let z = t.add(db, B, F, Library);
            t.end();
            t.phase(B, Step::Main1);
            let z = t.zone(z, Exile);
            t.aim = O(c);
            t.land(z);
            t.ctr(c, 1);
            t.tokens("Food", 1);
            t.next();
            let z = t.g.player(A).exile[0];
            t.free(z);
            t.ctr(c, 2);
            t.tokens("Food", 2);
        }
        "Roost of Drakes" => {
            let c = t.add(db, A, n, Hand);
            t.kick(c);
            t.has(t.token("Drake", 2, 2), "Flying");
            let x = t.add(db, A, "Roost of Drakes", Hand);
            t.kick(x);
            t.tokens("Drake", 3);
        }
        "Rosecot Knight" => {
            for yes in [false, true] {
                let mut t = t.clone();
                if yes {
                    t.add(db, A, AX, Library);
                }
                let entry = t.add(db, A, n, Hand);
                t.cast(entry);
                let c = t.find(A, n);
                if yes {
                    t.held(A, AX);
                }
                t.ctr(c, i32::from(!yes));
                t.has(c, "Vigilance");
            }
        }
        "Rundvelt Hordemaster" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, "Mons's Goblin Raiders", Battlefield);
            t.pt(x, 2, 2);
            let z = t.add(db, A, "Mons's Goblin Raiders", Library);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            let z = t.zone(z, Exile);
            t.free(z);
            t.find(A, "Mons's Goblin Raiders");
        }
        "Runeforge Champion" => {
            let x = t.add(db, A, "Rune of Might", Graveyard);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let z = t.zone(x, Hand);
            t.free(z);
            t.find(A, "Rune of Might");
        }
        "Saiba Syphoner" => {
            t.add(db, A, G, Graveyard);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.held(A, G);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            assert_eq!(t.count(&t.g.player(A).library, n), 1);
        }
        "Salt Road Ambushers" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Pyrotechnic Performer", Hand);
            let v = t.flip(a);
            t.ctr(v, 2);
        }
        "Sand Scout" => {
            for _ in 0..20 {
                t.add(db, B, I, Battlefield);
            }
            t.add(db, A, "Desert", Library);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.tap(t.find(A, "Desert"), true);
            let v = t.add(db, A, "Evolving Wilds", Battlefield);
            t.act(v);
            t.token("Warrior", 1, 1);
        }
        "Sarcophagus, Ship of the Dead" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            t.pt(x, 3, 2);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.ctr(c, 1);
        }
        "Savior of Ollenbock" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            t.aim = O(y);
            t.group(&[c, x]);
            t.ctr(c, 1);
            let v = t.zone(y, Exile);
            t.phase(A, Step::Main2);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            t.zone(v, Battlefield);
        }
        "Scourge of the Throne" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            t.group(&[c, x]);
            t.ctr(c, 1);
            t.tap(x, false);
            t.tap(c, false);
            t.attack(c);
            t.tap(c, true);
            t.phase(A, Step::Main2);
        }
        "Scute Swarm" => {
            let c = t.add(db, A, n, Battlefield);
            let l = t.add(db, A, F, Hand);
            t.land(l);
            let v = t.token("Insect", 1, 1);
            assert_eq!(t.name(v), n);
        }
        "Seatower Imprisonment" => {
            let y = t.add(db, B, BAL, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            let c = t.add(db, A, n, Hand);
            t.spell(c, O(y));
            t.find(A, "Soldiers of the Watch");
            t.attack(x);
            assert!(!t.blocks(x, y));
        }
        "Secret Plans" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, "Pyrotechnic Performer", Hand);
            let v = t.mask(x);
            t.pt(v, 2, 3);
            t.act(v);
            t.hands(1, 0);
        }
        "Semblance Anvil" => {
            let z = t.add(db, A, BEAR, Hand);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.zone(z, Exile);
            let x = t.add(db, A, BAL, Hand);
            let before =
                t.g.battlefield
                    .iter()
                    .filter(|&&v| t.g.obj(v).tapped)
                    .count();
            t.cast(x);
            assert_eq!(
                t.g.battlefield
                    .iter()
                    .filter(|&&v| t.g.obj(v).tapped)
                    .count(),
                before + 2
            );
        }
        "Shackle Slinger" => {
            let c = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            let sh = t.add(db, A, SH, Hand);
            t.spell(sh, P(B));
            t.tap(y, false);
            let sh = t.add(db, A, SH, Hand);
            t.spell(sh, P(B));
            t.tap(y, true);
            t.ctr(y, 0);
        }
        "Shade's Form" => {
            let y = t.add(db, B, BAL, Battlefield);
            let c = t.add(db, A, n, Hand);
            t.spell(c, O(y));
            t.phase(B, Step::Main1);
            t.act(y);
            t.pt(y, 5, 5);
            t.phase(A, Step::Main1);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(y));
            let z = t.find(A, BAL);
            t.pt(z, 4, 4);
        }
        "Shadow of the Second Sun" => {
            let entry = t.add(db, A, n, Hand);
            t.spell(entry, P(B));
            let c = t.find(A, n);
            t.phase(B, Step::Main2);
            let prev = t.lib(B);
            t.phase(A, Step::Main1);
            assert_eq!(t.lib(B), prev - 1);
        }
        "Shagrat, Loot Bearer" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, AX, Battlefield);
            t.attack(c);
            assert_eq!(t.g.obj(x).attached_to, Some(c));
            t.token("Army", 1, 1);
        }
        "Shanna, Purifying Blade" => {
            t.count = Some(3);
            let c = t.add(db, A, n, Battlefield);
            t.hit(c);
            t.end();
            t.life(43, 37);
            t.hands(3, 0);
        }
        "Shard of the Void Dragon" => {
            let c = t.add(db, A, n, Battlefield);
            let z = t.add(db, B, MEM, Battlefield);
            t.attack(c);
            t.zone(z, Graveyard);
            t.ctr(c, 2);
        }
        "Sigardian Evangel" => {
            let y = t.add(db, B, BAL, Battlefield);
            t.aim = O(y);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.tap(y, true);
            t.held(A, n);
            t.end();
            t.dead(A, n);
            t.hands(0, 0);
        }
        "Silumgar Assassin" => {
            let y = t.add(db, B, V, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            let x = t.find(B, V);
            let c = t.add(db, A, n, Hand);
            let c = t.flip(c);
            t.ctr(c, 1);
            t.zone(x, Graveyard);
            t.next();
            t.attack(c);
            assert!(!t.blocks(c, y));
        }
        "Silumgar Scavenger" => {
            let x = t.add(db, A, BEAR, Battlefield);
            t.prefer = BEAR;
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.zone(x, Graveyard);
            t.ctr(c, 1);
            t.has(c, "Haste");
            t.phase(B, Step::Main1);
            assert!(!t.kw(c, "Haste"));
        }
        "Slimy Piper" => {
            for amount in [2, 3] {
                let mut t = t.clone();
                for _ in 0..amount {
                    t.add(db, A, BEAR, Battlefield);
                }
                let c = t.add(db, A, n, Battlefield);
                t.attack(c);
                let delta = if amount == 2 { 1 } else { 2 };
                t.pt(c, 2 + delta, 1 + delta);
                assert_eq!(t.kw(c, "Indestructible"), amount == 3);
            }
        }
        "Smirking Spelljacker" => {
            let c = t.add(db, A, n, Hand);
            t.phase(B, Step::Main1);
            let z = t.add(db, B, BEAR, Hand);
            t.submit(Action::cast(z, vec![]));
            t.submit(Action::Pass);
            t.cast(c);
            let c = t.find(A, n);
            t.check(t.last(z), Exile);
            t.attack(c);
            t.find(A, BEAR);
        }
        "Snare Tactician" => {
            let c = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            let cyc = t.add(db, A, "Street Wraith", Hand);
            t.act(cyc);
            t.tap(y, true);
        }
        "Sokka and Suki" => {
            let z = t.add(db, A, AX, Battlefield);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            assert_eq!(t.g.obj(z).attached_to, Some(c));
            let a = t.add(db, A, AX, Hand);
            t.cast(a);
            t.tokens("Ally", 1);
        }
        "Solitary Defiance" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            t.add(db, A, MEM, Library);
            t.add(db, A, V, Library);
            t.attack(x);
            t.tap(x, false);
            t.hands(1, 0);
            assert_eq!(t.g.player(A).graveyard.len(), 1);
            t.has(x, "Vigilance");
            let ward = |t: &Test| {
                t.g.card_view(x).keywords.iter().any(
                    |k| matches!(k,mtg_engine::card::Keyword::Ward(cost) if cost.mana.generic==2),
                )
            };
            assert!(ward(&t));
            t.phase(A, Step::Main2);
            t.add(db, A, MEM, Battlefield);
            assert!(!t.kw(x, "Vigilance"));
            assert!(!ward(&t));
        }
        "Soul Tithe" => {
            for pay in [true, false] {
                let mut t = t.clone();
                t.yes = pay;
                let y = t.add(db, B, BAL, Battlefield);
                let c = t.add(db, A, n, Hand);
                t.spell(c, O(y));
                t.phase(B, Step::Upkeep);
                if pay {
                    t.still(y);
                } else {
                    t.zone(y, Graveyard);
                }
            }
        }
        "Species 8472" => {
            let z = t.add(db, B, MEM, Battlefield);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.life(46, 40);
            t.next();
            t.attack(c);
            assert!(!t.blocks(c, z));
        }
        "Species Specialist" => {
            t.add(db, A, S, Battlefield);
            t.add(db, A, S, Battlefield);
            t.prefer = "Bear";
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let y = t.add(db, B, BAL, Battlefield);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(y));
            t.hands(0, 0);
            let x = t.add(db, A, BEAR, Battlefield);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.hands(1, 0);
        }
        "Specimen Collector" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let z = t.token("Squirrel", 1, 1);
            t.token("Crab", 0, 3);
            t.aim = O(z);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            t.tokens("Squirrel", 2);
        }
        "Speedway Fanatic" => {
            let c = t.add(db, A, n, Battlefield);
            let a = t.add(db, A, "Smuggler's Copter", Hand);
            t.cast(a);
            let x = t.find(A, "Smuggler's Copter");
            t.act(x);
            t.tap(c, true);
            t.has(x, "Haste");
            t.attack(x);
        }
        "Spirited Simulacrum" => {
            t.add(db, A, MEM, Library);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            assert!(t
                .g
                .battlefield
                .iter()
                .any(|&x| t.g.obj(x).tapped && t.g.obj(x).controller == A));
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            t.held(A, MEM);
        }
        "Spiteful Squad" => {
            let x = t.add(db, A, BEAR, Battlefield);
            t.aim = O(x);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.ctr(c, 2);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            t.ctr(x, 2);
        }
        "Squee, Dubious Monarch" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.attack(c);
            let v = t.token("Goblin", 1, 1);
            t.tap(v, true);
            t.phase(A, Step::Main2);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            let z = t.last(c);
            for _ in 0..4 {
                t.add(db, A, F, Graveyard);
            }
            assert!(t.can(z));
            t.free(z);
            t.find(A, n);
        }
        "Stadium Tidalmage" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            assert_eq!(t.lib(A), 29);
            t.next();
            t.attack(c);
            assert_eq!(t.lib(A), 27);
            t.hands(1, 1);
            assert_eq!(t.g.player(A).graveyard.len(), 2);
        }
        "Star Charter" => {
            for lose in [true, false] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                if lose {
                    let cyc = t.add(db, A, "Street Wraith", Hand);
                    t.act(cyc);
                }
                t.add(db, A, BEAR, Library);
                t.end();
                if lose {
                    t.held(A, BEAR);
                } else {
                    t.hands(0, 0);
                }
            }
        }
        "Starfield of Nyx" => {
            let c = t.add(db, A, n, Battlefield);
            for _ in 0..4 {
                t.add(db, A, "Glorious Anthem", Battlefield);
            }
            let x = t.add(db, A, "Glorious Anthem", Graveyard);
            t.up();
            let x = t.zone(x, Battlefield);
            t.pt(x, 8, 8);
        }
        "Starseer Mentor" => {
            let c = t.add(db, A, n, Battlefield);
            t.end();
            t.life(40, 40);
            t.next();
            let x = t.add(db, A, SH, Hand);
            t.spell(x, P(A));
            t.end();
            t.life(38, 37);
        }
        "Steward of the Harvest" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let z = t.add(db, A, "Evolving Wilds", Graveyard);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.zone(z, Exile);
            t.act(x);
            t.zone(x, Graveyard);
            assert_eq!(t.lib(A), 29);
        }
        "Storm, Windrider" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            let y = t.add(db, B, DRAKE, Battlefield);
            let l = t.add(db, A, G, Hand);
            t.spell(l, O(x));
            t.has(x, "Flying");
            t.attack(x);
            assert!(!t.blocks(x, y));
        }
        "Stormscape Battlemage" => {
            for k in [vec![0], vec![1], vec![0, 1]] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Hand);
                let y = t.add(db, B, DRAKE, Battlefield);
                for _ in 0..3 {
                    t.add(db, B, I, Hand);
                }
                let mut a = Action::cast(c, vec![]);
                if let Action::Cast { choices, .. } = &mut a {
                    choices.kicked = k.contains(&0);
                    if k.contains(&1) {
                        choices.optional_costs = vec![0];
                    }
                }
                t.run(a);
                let l = k.contains(&0);
                let r = k.contains(&1);
                if n == "Ana Battlemage" {
                    t.hands(0, if l { 0 } else { 3 });
                    t.tap(y, r);
                    t.life(40, if r { 38 } else { 40 });
                } else if n == "Stormscape Battlemage" {
                    t.life(if l { 43 } else { 40 }, 40);
                    if r {
                        t.zone(y, Graveyard);
                    } else {
                        t.still(y)
                    }
                } else {
                    if l {
                        t.zone(y, Graveyard);
                    } else {
                        t.still(y)
                    }
                    t.hands(if r { 2 } else { 0 }, 3);
                }
            }
        }
        "Subterfuge" => {
            let x = t.add(db, A, BEAR, Battlefield);
            t.aim = O(x);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.has(x, "Flying");
            t.hit(x);
            t.hands(2, 0);
        }
        "Sunscape Battlemage" => {
            for k in [vec![0], vec![1], vec![0, 1]] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Hand);
                let y = t.add(db, B, DRAKE, Battlefield);
                for _ in 0..3 {
                    t.add(db, B, I, Hand);
                }
                let mut a = Action::cast(c, vec![]);
                if let Action::Cast { choices, .. } = &mut a {
                    choices.kicked = k.contains(&0);
                    if k.contains(&1) {
                        choices.optional_costs = vec![0];
                    }
                }
                t.run(a);
                let l = k.contains(&0);
                let r = k.contains(&1);
                if n == "Ana Battlemage" {
                    t.hands(0, if l { 0 } else { 3 });
                    t.tap(y, r);
                    t.life(40, if r { 38 } else { 40 });
                } else if n == "Stormscape Battlemage" {
                    t.life(if l { 43 } else { 40 }, 40);
                    if r {
                        t.zone(y, Graveyard);
                    } else {
                        t.still(y)
                    }
                } else {
                    if l {
                        t.zone(y, Graveyard);
                    } else {
                        t.still(y)
                    }
                    t.hands(if r { 2 } else { 0 }, 3);
                }
            }
        }
        "Super State" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let c = t.add(db, A, n, Hand);
            t.spell(c, O(x));
            t.pt(x, 9, 9);
            for k in ["Flying", "FirstStrike", "Trample", "Haste"] {
                t.has(x, k);
            }
            t.hit(x);
            t.life(40, 31);
            for p in [C, D] {
                assert_eq!(t.g.player(p).life, 31);
            }
        }
        "Support Mission" => {
            t.add(db, A, F, Battlefield);
            let c = t.add(db, A, n, Battlefield);
            for j in 1..=5 {
                let x = t.add(db, A, BEAR, Hand);
                t.cast(x);
                t.ctr(c, j);
                let z = *t.g.battlefield.last().unwrap();
                t.ctr(z, if j == 5 { 2 } else { 1 });
            }
        }
        "Surtland Flinger" => {
            for card in [BEAR, "Hill Giant"] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                let x = t.add(db, A, card, Battlefield);
                t.prefer = card;
                t.attack(c);
                t.zone(x, Graveyard);
                t.life(40, if card == BEAR { 38 } else { 34 });
            }
        }
        "Sword of Forge and Frontier" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            t.equip(c, x);
            t.pt(x, 4, 4);
            t.add(db, A, F, Library);
            t.add(db, A, I, Library);
            t.hit(x);
            let v = t.g.player(A).exile.clone();
            assert_eq!(v.len(), 2);
            for z in v {
                t.land(z);
            }
            assert_eq!(t.g.battlefield.len(), 33);
        }
        "Sword of Truth and Justice" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            t.aim = O(x);
            t.equip(c, x);
            t.pt(x, 4, 4);
            t.hit(x);
            t.ctr(x, 2);
        }
        "Synthesizer Labship" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let z = t.add(db, A, AX, Battlefield);
            let c = t.add(db, A, n, Battlefield);
            t.act(c);
            t.ctr(c, 2);
            t.aim = O(z);
            t.phase(A, Step::BeginCombat);
            t.has(z, "Flying");
            t.pt(z, 2, 2);
        }
        "Syr Vondam, Sunstar Exemplar" => {
            let c = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            t.aim = O(y);
            let x = t.add(db, A, BEAR, Battlefield);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.ctr(c, 1);
            t.life(41, 40);
            let x = t.add(db, A, BEAR, Battlefield);
            let z = t.add(db, A, "Swords to Plowshares", Hand);
            t.spell(z, O(x));
            t.ctr(c, 2);
            t.life(44, 40);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            t.zone(y, Graveyard);
        }
        "Taeko, the Patient Avalanche" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.tap(c, true);
            let x = t.add(db, A, BEAR, Battlefield);
            let z = t.add(db, A, "Unsummon", Hand);
            t.spell(z, O(x));
            t.ctr(c, 1);
            t.next();
            let y = t.add(db, B, BAL, Battlefield);
            t.aim = O(c);
            t.attack(c);
            assert!(!t.blocks(c, y));
        }
        "Temmet, Vizier of Naktamun" => {
            let c = t.add(db, A, n, Graveyard);
            let x = t.add(db, A, "Raise the Alarm", Hand);
            t.cast(x);
            t.act(c);
            let z = t.tokens("Soldier", 2)[0];
            let y = t.add(db, B, BAL, Battlefield);
            t.aim = O(z);
            t.attack(z);
            t.pt(z, 2, 2);
            assert!(!t.blocks(z, y));
        }
        "Territory Forge" => {
            let z = t.add(db, B, "Evolving Wilds", Battlefield);
            t.aim = O(z);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.zone(z, Exile);
            t.act(c);
            t.zone(c, Graveyard);
            assert_eq!(t.lib(A), 29);
        }
        "Tersa Lightshatter" => {
            for count in [4, 5] {
                let mut t = t.clone();
                for _ in 0..count {
                    t.add(db, A, BEAR, Graveyard);
                }
                t.add(db, A, BEAR, Hand);
                t.add(db, A, BEAR, Hand);
                let entry = t.add(db, A, n, Hand);
                t.cast(entry);
                let c = t.find(A, n);
                assert_eq!(t.g.player(A).graveyard.len(), count + 2);
                t.hands(2, 0);
                t.attack(c);
                t.phase(A, Step::Main2);
                let ex = &t.g.player(A).exile;
                if count == 5 {
                    assert!(t.can(ex[0]))
                } else {
                    assert!(ex.is_empty())
                }
            }
        }
        "The Belligerent" => {
            let y = t.add(db, A, BAL, Battlefield);
            let c = t.add(db, A, n, Battlefield);
            t.act(c);
            t.tap(y, true);
            let v = t.add(db, A, MEM, Library);
            t.attack(c);
            t.tokens("Treasure", 1);
            t.phase(A, Step::Main2);
            assert!(t.can(v));
            t.free(v);
        }
        "The Council of Four" => {
            let c = t.add(db, A, n, Battlefield);
            let cyc = t.add(db, A, "Street Wraith", Hand);
            t.act(cyc);
            t.hands(1, 0);
            let cyc = t.add(db, A, "Street Wraith", Hand);
            t.act(cyc);
            t.hands(3, 0);
            let sh = t.add(db, A, SH, Hand);
            t.spell(sh, P(B));
            t.tokens("Knight", 0);
            let sh = t.add(db, A, SH, Hand);
            t.spell(sh, P(B));
            t.token("Knight", 2, 2);
        }
        "The Goose Mother" => {
            for j in [2, 3] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Hand);
                t.cast_x(c, j);
                let c = t.find(A, n);
                t.ctr(c, j as i32);
                let k = ((j + 1) / 2) as usize;
                t.tokens("Food", k);
                t.next();
                t.attack(c);
                t.tokens("Food", k - 1);
                t.hands(2, 1);
            }
        }
        "The Great Goblin" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, "Mons's Goblin Raiders", Battlefield);
            let z = t.add(db, A, "Battlegrowth", Hand);
            t.spell(z, O(x));
            t.life(40, 38);
            let v = t.add(db, A, MEM, Library);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            let v = t.zone(v, Exile);
            t.free(v);
            t.find(A, MEM);
        }
        "The Master of Keys" => {
            let x = t.add(db, A, "Holy Strength", Graveyard);
            let c = t.add(db, A, n, Hand);
            t.cast_x(c, 2);
            let c = t.find(A, n);
            t.pt(c, 5, 5);
            assert_eq!(t.g.player(A).graveyard.len(), 5);
            assert!(t.can(x));
            t.free(x);
            assert_eq!(t.g.player(A).exile.len(), 3);
        }
        "The Prismatic Piper" => {
            let mut g = Game::new(2, 4);
            let a = g.add_commander(A, db.get(n).unwrap());
            for _ in 0..12 {
                g.create_card(A, db.get(SH).unwrap(), Library);
                g.create_card(B, db.get(F).unwrap(), Library);
            }
            g.start(A, 7);
            assert!(g.is_commander(a));
            assert_eq!(g.color_identity(A), vec![Color::R]);
        }
        "The Spear of Bashenga" => {
            let y = t.add(db, B, BAL, Battlefield);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let x = t.add(db, A, BEAR, Battlefield);
            t.equip(c, x);
            t.pt(x, 4, 4);
            t.has(x, "Vigilance");
            t.end();
            t.hands(1, 0);
            t.until(|g| g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.run(Action::DeclareAttackers {
                attackers: vec![(y, P(A))],
            });
            t.phase(A, Step::Main1);
            t.tap(y, true);
            t.attack(x);
            t.zone(y, Graveyard);
        }
        "The Spot, Living Portal" => {
            let y = t.add(db, B, BAL, Battlefield);
            let x = t.add(db, B, BEAR, Graveyard);
            t.aim = O(y);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let x = t.zone(x, Exile);
            let y = t.zone(y, Exile);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            t.zone(x, Hand);
            t.zone(y, Hand);
            assert_eq!(t.name(t.g.player(A).library[0]), n);
        }
        "The Swarmlord" => {
            let a =
                t.g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
            t.cast(a);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.pt(c, 7, 7);
            let z = t.add(db, A, "Hangarback Walker", Hand);
            t.cast_x(z, 1);
            let x = t.find(A, "Hangarback Walker");
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.hands(1, 0);
        }
        "Thelon's Chant" => {
            for has in [false, true] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                let l = t.add(db, A, if n == "Thelon's Chant" { S } else { F }, Hand);
                if has {
                    t.add(db, A, BEAR, Battlefield);
                }
                t.land(l);
                if has {
                    t.pt(t.find(A, BEAR), 1, 1);
                    t.life(40, 40);
                } else {
                    t.life(37, 40);
                }
                t.yes = has;
                t.up();
                if has {
                    t.still(c);
                } else {
                    t.zone(c, Graveyard);
                }
            }
        }
        "Thought-Stalker Warlock" => {
            for hit in [false, true] {
                let mut t = t.clone();
                t.add(db, B, F, Hand);
                t.add(db, B, BEAR, Hand);
                if hit {
                    let sh = t.add(db, A, SH, Hand);
                    t.spell(sh, P(B));
                }
                let entry = t.add(db, A, n, Hand);
                t.cast(entry);
                let c = t.find(A, n);
                t.has(c, "Menace");
                t.hands(0, 1);
                if hit {
                    t.dead(B, BEAR)
                }
            }
        }
        "Thrakkus the Butcher" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, "Shivan Dragon", Battlefield);
            t.attack(c);
            t.pt(c, 6, 4);
            t.pt(x, 10, 5);
            t.phase(B, Step::Main1);
            t.pt(x, 5, 5);
        }
        "Thranduil the Strategist" => {
            let c = t.add(db, A, n, Battlefield);
            let l = t.add(db, A, F, Hand);
            t.land(l);
            let x = t.token("Elf", 1, 1);
            t.next();
            t.mana(x);
        }
        "Thranduil, the Elvenking" => {
            let c = t.add(db, A, n, Battlefield);
            t.add(db, A, "Llanowar Elves", Graveyard);
            t.mana(c);
            let z = t.add(db, A, "Thranduil the Strategist", Hand);
            t.cast(z);
            t.hands(1, 0);
            assert_eq!(t.lib(A), 28);
        }
        "Thundermane Dragon" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Library);
            assert!(!t.can(x));
            let z = t.add(db, A, BAL, Library);
            assert!(t.can(z));
            t.free(z);
            let y = t.find(A, BAL);
            t.has(y, "Haste");
            t.phase(B, Step::Main1);
            assert!(!t.kw(y, "Haste"));
        }
        "Tidecaller Mentor" => {
            for amt in [6, 7] {
                let mut t = t.clone();
                for _ in 0..amt {
                    t.add(db, A, MEM, Graveyard);
                }
                let y = t.add(db, B, BAL, Battlefield);
                t.aim = O(y);
                let entry = t.add(db, A, n, Hand);
                t.cast(entry);
                let c = t.find(A, n);
                if amt == 7 {
                    t.zone(y, Hand);
                } else {
                    t.still(y);
                }
            }
        }
        "Time Beetle" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, "As Foretold", Battlefield);
            t.up();
            t.ctr(x, 1);
            t.hit(c);
            t.ctr(x, 2);
        }
        "Tombstone, Career Criminal" => {
            let x = t.add(db, A, "Green Goblin, Nemesis", Graveyard);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.zone(x, Hand);
        }
        "Tori D'Avenant, Fury Rider" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, V, Battlefield);
            let y = t.add(db, A, "Mons's Goblin Raiders", Battlefield);
            t.group(&[c, x, y]);
            t.tap(x, false);
            t.tap(c, false);
            t.pt(x, 3, 2);
            t.pt(y, 2, 2);
            t.has(y, "Trample");
            assert!(!t.kw(x, "Trample"));
        }
        "Tornado Elemental" => {
            let z = t.add(db, B, DRAKE, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.zone(z, Graveyard);
            t.still(y);
            t.next();
            t.attack(c);
            assert!(t.blocks(c, y));
            t.run(Action::DeclareBlockers {
                blocks: vec![(y, c)],
            });
            t.phase(A, Step::Main2);
            t.life(40, 34);
            t.still(y);
        }
        "Tourach's Chant" => {
            for has in [false, true] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                let l = t.add(db, A, if n == "Thelon's Chant" { S } else { F }, Hand);
                if has {
                    t.add(db, A, BEAR, Battlefield);
                }
                t.land(l);
                if has {
                    t.pt(t.find(A, BEAR), 1, 1);
                    t.life(40, 40);
                } else {
                    t.life(37, 40);
                }
                t.yes = has;
                t.up();
                if has {
                    t.still(c);
                } else {
                    t.zone(c, Graveyard);
                }
            }
        }
        "Trail of Mystery" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, "Pyrotechnic Performer", Hand);
            let v = t.mask(x);
            t.hands(1, 0);
            t.act(v);
            t.pt(v, 5, 4);
            t.phase(B, Step::Main1);
            t.pt(v, 3, 2);
        }
        "Transcendent Archaic" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.has(c, "Vigilance");
            let draws = 30 - t.lib(A);
            assert!((2..=5).contains(&draws));
            t.hands(draws - 2, 0);
            assert_eq!(t.g.player(A).graveyard.len(), 2);
        }
        "Traveling Botanist" => {
            for card in [F, BEAR] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                let z = t.add(db, A, card, Library);
                t.attack(c);
                t.zone(z, if card == F { Hand } else { Graveyard });
            }
        }
        "Trawler Drake" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.pt(c, 1, 1);
            let x = t.add(db, A, MEM, Hand);
            t.cast(x);
            t.ctr(c, 1);
            let sh = t.add(db, A, SH, Hand);
            t.spell(sh, P(B));
            t.pt(c, 2, 2);
        }
        "Treacherous Vampire" => {
            for count in [0, 8] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                for _ in 0..count {
                    t.add(db, A, MEM, Graveyard);
                }
                t.attack(c);
                if count == 0 {
                    t.zone(c, Graveyard);
                } else {
                    assert_eq!(t.g.player(A).exile.len(), 1);
                    t.pt(c, 6, 6);
                    let k = t.add(db, A, "Murder", Hand);
                    t.spell(k, O(c));
                    t.life(34, 40);
                }
            }
        }
        "Trespasser's Curse" => {
            let entry = t.add(db, A, n, Hand);
            t.spell(entry, P(B));
            let c = t.find(A, n);
            let x = t.add(db, A, BEAR, Hand);
            t.cast(x);
            t.life(40, 40);
            t.phase(B, Step::Main1);
            let y = t.add(db, B, BEAR, Hand);
            t.cast(y);
            t.life(41, 39);
        }
        "Trove of Temptation" => {
            let c = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            t.end();
            t.tokens("Treasure", 1);
            t.until(|g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
            assert!(t
                .g
                .clone()
                .submit(B, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
            t.run(Action::DeclareAttackers {
                attackers: vec![(y, P(A))],
            });
        }
        "True Identity" => {
            let c = t.add(db, A, n, Hand);
            t.flip(c);
            t.hands(1, 0);
            let x = t.add(db, A, "Pyrotechnic Performer", Hand);
            t.flip(x);
            t.hands(1, 0);
        }
        "Trygon Prime" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            let c = t.add(db, A, n, Battlefield);
            t.aim = O(x);
            t.group(&[c, x]);
            t.ctr(c, 1);
            t.ctr(x, 1);
            assert!(!t.blocks(x, y));
        }
        "Tuvasa the Sunlit" => {
            let c = t.add(db, A, n, Battlefield);
            for j in [1, 2] {
                let x = t.add(db, A, "Glorious Anthem", Hand);
                t.cast(x);
                t.hands(1, 0);
                t.pt(c, 1 + 2 * j, 1 + 2 * j);
            }
        }
        "U.S.S. Defiant, Tough Little Ship" => {
            let z = t.add(db, B, AX, Battlefield);
            let v = t.add(db, A, "Craw Wurm", Battlefield);
            t.aim = O(z);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.zone(z, Graveyard);
            t.act(c);
            t.tap(v, true);
            t.has(c, "Flying");
            t.has(c, "Hexproof");
        }
        "U.S.S. Farragut, Bold Explorer" => {
            let c = t.add(db, A, n, Battlefield);
            t.add(db, A, BEAR, Hand);
            let l = t.add(db, A, F, Hand);
            t.land(l);
            let z = t.find(A, BEAR);
            t.has(z, "Haste");
            t.end();
            t.zone(z, Library);
            t.hands(1, 0);
            assert_eq!(t.name(t.g.player(A).library[0]), BEAR);
        }
        "U.S.S. Reliant, From Hell's Heart" => {
            let x = t.add(db, A, BEAR, Graveyard);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let z = t.zone(x, Battlefield);
            t.ctr(z, 1);
            let x = z;
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.zone(x, Exile);
        }
        "Ulamog's Reclaimer" => {
            let x = t.add(db, A, SH, Graveyard);
            let z = t.add(db, B, BEAR, Exile);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.zone(x, Hand);
            t.zone(z, Graveyard);
        }
        "Ultima Weapon" => {
            let c = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            t.equip(c, x);
            t.pt(x, 9, 9);
            t.aim = O(y);
            t.attack(x);
            t.zone(y, Graveyard);
        }
        "Undead Alchemist" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, ZOMBIE, Battlefield);
            let y = t.add(db, B, BEAR, Library);
            t.hit(x);
            t.life(40, 40);
            assert_eq!(t.lib(B), 29);
            t.check(t.last(y), Exile);
            t.token("Zombie", 2, 2);
        }
        "Undercover Butler" => {
            for hit in [true, false] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                let y = t.add(db, B, BAL, Battlefield);
                if hit {
                    let sh = t.add(db, A, SH, Hand);
                    t.spell(sh, P(B));
                }
                t.attack(c);
                assert_eq!(t.blocks(c, y), hit);
            }
        }
        "Unesh, Criosphinx Sovereign" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            assert_eq!(t.lib(A), 26);
            assert_eq!(t.g.player(A).graveyard.len() + t.hand(A), 4);
            t.has(c, "Flying");
        }
        "Urabrask's Forge" => {
            let c = t.add(db, A, n, Battlefield);
            for j in [1, 2] {
                t.phase(A, Step::BeginCombat);
                t.ctr(c, j);
                let x = t.token("Horror", j, 1);
                t.has(x, "Haste");
                t.has(x, "Trample");
                t.end();
                t.tokens("Horror", 0);
                t.next();
            }
        }
        "Valiant Emberkin" => {
            let x = t.add(db, A, "Goldspan Dragon", Battlefield);
            t.aim = O(x);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.pt(x, 5, 4);
            t.attack(c);
            t.pt(x, 6, 4);
            let l = t.add(db, A, G, Hand);
            t.spell(l, O(x));
            t.tokens("Treasure", 2);
        }
        "Valkyrie's Sword" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let x = t.token("Angel", 6, 5);
            t.has(x, "Flying");
            t.has(x, "Vigilance");
            assert_eq!(t.g.obj(c).attached_to, Some(x));
            let z = t.add(db, A, BEAR, Battlefield);
            t.equip(c, z);
            t.pt(z, 4, 3);
            t.pt(x, 4, 4);
        }
        "Vampire Gourmand" => {
            let c = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            t.attack(c);
            t.zone(x, Graveyard);
            t.hands(1, 0);
            assert!(!t.blocks(c, y));
        }
        "Vampire Socialite" => {
            for hit in [true, false] {
                let mut t = t.clone();
                let v = t.add(db, A, "Vampire Nighthawk", Battlefield);
                if hit {
                    let sh = t.add(db, A, SH, Hand);
                    t.spell(sh, P(B));
                }
                let entry = t.add(db, A, n, Hand);
                t.cast(entry);
                let c = t.find(A, n);
                t.ctr(v, i32::from(hit));
                let z = t.add(db, A, "Vampire Nighthawk", Hand);
                t.cast(z);
                t.ctr(*t.g.battlefield.last().unwrap(), i32::from(hit));
            }
        }
        "Vanquisher's Banner" => {
            t.prefer = "Bear";
            let x = t.add(db, A, BEAR, Battlefield);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.pt(x, 3, 3);
            for (card, num) in [(DRAKE, 0), (BEAR, 1)] {
                let z = t.add(db, A, card, Hand);
                t.cast(z);
                t.hands(num, 0);
            }
        }
        "Vaporous Djinn" => {
            for pay in [true, false] {
                let mut t = t.clone();
                t.yes = pay;
                let c = t.add(db, A, n, Battlefield);
                t.up();
                assert_eq!(t.g.battlefield.contains(&c), pay);
            }
        }
        "Vastwood Zendikon" => {
            let c = t.add(db, A, n, Hand);
            let x = t.find(A, F);
            t.spell(c, O(x));
            t.pt(x, 6, 4);
            assert!(t.kind(x, "Elemental"));
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.held(A, F);
        }
        "Veil of Birds" => {
            let c = t.add(db, A, n, Battlefield);
            t.phase(B, Step::Main1);
            let z = t.add(db, B, SH, Hand);
            t.spell(z, P(A));
            t.pt(c, 1, 1);
            t.has(c, "Flying");
            assert!(t.kind(c, "Bird"));
        }
        "Vengeance Mission" => {
            let c = t.add(db, A, n, Battlefield);
            for k in 1..=7 {
                let z = t.add(db, A, MEM, Hand);
                t.cast(z);
                let x = t.find(A, MEM);
                let a = t.add(db, A, SH, Hand);
                t.add(db, A, R, Battlefield);
                t.spell(a, O(x));
                t.ctr(c, k);
                t.life(40, 40 - k - i32::from(k == 7));
            }
        }
        "Venom Connoisseur" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            for (name, flag) in [(MEM, false), (BAL, true)] {
                let z = t.add(db, A, name, Hand);
                t.cast(z);
                t.has(c, "Deathtouch");
                assert_eq!(t.kw(x, "Deathtouch"), flag);
            }
            t.phase(B, Step::Main1);
            assert!(!t.kw(c, "Deathtouch"));
        }
        "Verdant Succession" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            let z = t.add(db, A, BEAR, Library);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(x));
            t.zone(x, Graveyard);
            t.zone(z, Battlefield);
        }
        "Vesuvan Duplimancy" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            let l = t.add(db, A, G, Hand);
            t.spell(l, O(x));
            t.pt(x, 5, 5);
            t.token("Bear", 2, 2);
        }
        "Vivisection Evangelist" => {
            let y = t.add(db, B, BAL, Battlefield);
            let v = t.add(db, A, "Ichorclaw Myr", Battlefield);
            t.hit(v);
            t.next();
            t.hit(v);
            t.next();
            t.hit(v);
            t.phase(A, Step::Main2);
            t.aim = O(y);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.zone(y, Graveyard);
        }
        "Vraska, the Cutting Glare" => {
            let y = t.add(db, B, BAL, Battlefield);
            t.aim = O(y);
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.zone(y, Graveyard);
            let z =
                t.g.battlefield
                    .iter()
                    .copied()
                    .find(|&z| t.kind(z, "Treasure") && t.g.obj(z).controller == B)
                    .unwrap();
            assert!(t.g.obj(z).token);
            t.has(c, "Deathtouch");
        }
        "Vulpine Harvester" => {
            let v = t.add(db, A, AX, Graveyard);
            let c = t.add(db, A, n, Battlefield);
            t.attack(c);
            t.zone(v, Battlefield);
        }
        "Warped Researcher" => {
            let c = t.add(db, A, n, Battlefield);
            let cyc = t.add(db, A, "Street Wraith", Hand);
            t.act(cyc);
            t.has(c, "Flying");
            t.has(c, "Shroud");
            t.phase(B, Step::Main1);
            assert!(!t.kw(c, "Flying"));
        }
        "Waste Not" => {
            for card in [BEAR, F, SH] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                t.add(db, B, card, Hand);
                let d = t.add(db, A, "Mind Rot", Hand);
                t.spell(d, P(B));
                t.dead(B, card);
                if card == BEAR {
                    t.token("Zombie", 2, 2);
                } else if card == F {
                    assert_eq!(t.g.player(A).pool.total(), 2)
                } else {
                    t.hands(1, 0)
                }
            }
        }
        "Waterspout Elemental" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            let c = t.add(db, A, n, Hand);
            t.kick(c);
            t.zone(x, Hand);
            t.zone(y, Hand);
            t.phase(B, Step::Main1);
            t.phase(B, Step::End);
            t.phase(A, Step::Main1);
            t.hands(2, 3);
        }
        "Weathered Sentinels" => {
            let c = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            t.until(|g| g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. }));
            t.run(Action::DeclareAttackers {
                attackers: vec![(y, P(A))],
            });
            t.attack(c);
            t.pt(c, 5, 8);
            t.has(c, "Indestructible");
            t.tap(c, false);
        }
        "Whispersteel Dagger" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, BEAR, Battlefield);
            t.equip(c, x);
            t.pt(x, 4, 2);
            let v = t.add(db, B, BEAR, Graveyard);
            t.hit(x);
            assert!(t.can(v));
            t.free(v);
            t.find(A, BEAR);
        }
        "Will Riker, First in the Field" => {
            let c = t.add(db, A, n, Battlefield);
            t.add(db, A, BEAR, Library);
            t.phase(A, Step::BeginCombat);
            assert_eq!(t.g.battlefield.len(), 32);
            t.end();
            assert_eq!(t.g.battlefield.len(), 30);
            assert_eq!(t.g.player(A).graveyard.len(), 2);
        }
        "Winter, Tormented Loner" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            t.prefer = BEAR;
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.zone(x, Graveyard);
            t.zone(y, Graveyard);
            t.pt(c, 1, 3);
        }
        "Withering Hex" => {
            let c = t.add(db, A, n, Hand);
            let y = t.add(db, B, BAL, Battlefield);
            t.spell(c, O(y));
            let a = t.find(A, n);
            for j in [1, 2] {
                let cyc = t.add(db, A, "Street Wraith", Hand);
                t.act(cyc);
                t.ctr(a, j);
                t.pt(y, 4 - j, 4 - j);
            }
        }
        "Woebringer Demon" => {
            let c = t.add(db, A, n, Battlefield);
            let y = t.add(db, B, BAL, Battlefield);
            t.phase(B, Step::Upkeep);
            t.zone(y, Graveyard);
            t.still(c);
            t.up();
            t.zone(c, Graveyard);
        }
        "Wolfcaller's Howl" => {
            for amt in [2, 3] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                for _ in 0..amt {
                    t.add(db, B, F, Hand);
                }
                t.up();
                t.tokens("Wolf", usize::from(amt == 3));
            }
        }
        "Wormfang Drake" => {
            for has in [true, false] {
                let mut t = t.clone();
                if has {
                    t.add(db, A, BEAR, Battlefield);
                }
                let c = t.add(db, A, n, Hand);
                t.cast(c);
                if has {
                    let c = t.find(A, n);
                    assert_eq!(t.g.player(A).exile.len(), 1);
                    let k = t.add(db, A, "Murder", Hand);
                    t.spell(k, O(c));
                    t.find(A, BEAR);
                } else {
                    t.dead(A, n);
                }
            }
        }
        "Wort, the Raidmother" => {
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.tokens("Goblin", 2);
            let x = t.add(db, A, SH, Hand);
            let a=t.legal(x).into_iter().find(|a|matches!(a,Action::Cast{choices,..} if choices.targets.iter().flatten().any(|&v|v==P(B))&&!choices.tap.is_empty())).unwrap();
            t.run(a);
            t.life(40, 36);
        }
        "Wrathful Raptors" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, SH, Hand);
            t.spell(x, O(c));
            t.life(40, 38);
        }
        "Wrathful Red Dragon" => {
            let c = t.add(db, A, n, Battlefield);
            let x = t.add(db, A, SH, Hand);
            t.spell(x, O(c));
            t.life(40, 38);
        }
        "Xenagos, God of Revels" => {
            let x = t.add(db, A, BEAR, Battlefield);
            let c = t.add(db, A, n, Battlefield);
            t.has(c, "Indestructible");
            assert!(!t.g.characteristics(c).types.has(CardType::Creature));
            t.aim = O(x);
            t.phase(A, Step::BeginCombat);
            t.pt(x, 4, 4);
            t.has(x, "Haste");
            t.phase(B, Step::Main1);
            t.pt(x, 2, 2);
        }
        "Yannik, Scavenging Sentinel" => {
            let x = t.add(db, A, BEAR, Battlefield);
            t.prefer = BEAR;
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            let z = t.zone(x, Exile);
            t.ctr(c, 2);
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            t.zone(z, Battlefield);
        }
        "Yosei, the Morning Star" => {
            let c = t.add(db, A, n, Battlefield);
            t.all = true;
            let v: Vec<_> =
                t.g.battlefield
                    .iter()
                    .copied()
                    .filter(|&x| t.g.obj(x).controller == B)
                    .collect();
            let k = t.add(db, A, "Murder", Hand);
            t.spell(k, O(c));
            for &x in &v {
                t.tap(x, true);
            }
            t.phase(B, Step::Main1);
            for &x in &v {
                t.tap(x, true);
            }
        }
        "Yuan Shao's Infantry" => {
            for alone in [true, false] {
                let mut t = t.clone();
                let c = t.add(db, A, n, Battlefield);
                let y = t.add(db, B, BAL, Battlefield);
                let x = t.add(db, A, BEAR, Battlefield);
                if alone {
                    t.attack(c);
                } else {
                    t.group(&[c, x]);
                }
                assert_eq!(t.blocks(c, y), !alone);
            }
        }
        "Zodiark, Umbral God" => {
            t.add(db, A, S, Battlefield);
            for _ in 0..3 {
                t.add(db, A, BEAR, Battlefield);
                t.add(db, B, BAL, Battlefield);
            }
            let entry = t.add(db, A, n, Hand);
            t.cast(entry);
            let c = t.find(A, n);
            t.ctr(c, 2);
            assert_eq!(t.count(&t.g.battlefield, BEAR), 2);
            assert_eq!(t.count(&t.g.battlefield, BAL), 2);
            t.has(c, "Indestructible");
        }
        _ => panic!("no independent effect test for {n}"),
    }
}
