//! Tests for Class upgrades, Level Up counters, Cases, and prototype costs.
//! Helper cards are fixture inputs. Effects, costs and outcomes use real game actions.
use super::*;
use mtg_engine::{
    card::{CardType, CounterKind},
    decision::{AltCast, Opt},
    scenario, CardDb, Event,
    Target::{Object as O, Player as P},
    Zone,
    Zone::{Battlefield, Exile, Graveyard, Hand},
};
const BEAR: &str = "Runeclaw Bear";
const MEM: &str = "Memnite";
const BAL: &str = "Rumbling Baloth";
const DRAKE: &str = "Wind Drake";

const SH: &str = "Shock";
fn ready(g: &Game) -> bool {
    matches!(g.pending(), Decision::Priority { .. }) && g.stack.is_empty() && g.cast_window().is_none()
}
#[derive(Clone)]
struct T {
    g: Game,
    aim: Target,
    yes: bool,
    pref: &'static str,
    mode: usize,
    all: bool,
    events: Vec<Event>,
    trace: bool,
}
impl T {
    fn new(g: Game) -> Self {
        Self {
            g,
            aim: P(B),
            yes: true,
            pref: "",
            mode: 0,
            all: false,
            events: vec![],
            trace: std::env::var_os("TRACE").is_some(),
        }
    }
    fn play(&mut self, a: Action) {
        let p = self.g.pending().player().expect("game has ended");
        if self.trace && !matches!(a, Action::Pass) {
            eprintln!("{:?} {:?} => {a:?}", self.g.step, self.g.pending());
        }
        let ev = self
            .g
            .submit(p, a.clone())
            .unwrap_or_else(|e| panic!("{p:?} {a:?} {e:?}"));
        if self.trace && !ev.is_empty() {
            eprintln!("EVENT {ev:?}")
        }
        self.events.extend(ev);
    }
    fn until(&mut self, done: impl Fn(&Game) -> bool) {
        for _ in 0..500 {
            if done(&self.g) {
                return;
            }
            let a = match self.g.pending() {
                Decision::PickOptions {
                    purpose: Purpose::Optional | Purpose::PayCost,
                    options,
                    ..
                } if matches!(options.first(), Some(Opt::Yes)) => Action::yes(self.yes),
                Decision::PickOptions {
                    purpose: Purpose::ChooseKeyword,
                    options,
                    ..
                } => {
                    assert_eq!(options.len(), 3);
                    Action::PickOptions {
                        picks: vec![self.mode],
                    }
                }
                Decision::Arrange {
                    purpose: Purpose::Surveil,
                    cards,
                    ..
                } => Action::Arrange {
                    piles: vec![vec![], cards],
                },
                Decision::PickNumber {
                    purpose: Purpose::LoopRepeat,
                    ..
                } => Action::PickNumber { n: 0 },
                Decision::PickCards { mut options, max, .. } => {
                    options.sort_by_key(|&x| self.name(x) != self.pref);
                    options.truncate(max);
                    Action::PickCards { cards: options }
                }
                Decision::PickTargets {
                    mut options,
                    min,
                    max,
                    ..
                } => {
                    options.sort_by_key(|&x| x != self.aim);
                    options.truncate(if self.all { max } else { max.min(1).max(min) });
                    Action::PickTargets { targets: options }
                }
                Decision::Priority { player, .. } if self.g.cast_window().is_some() && self.yes => {
                    let id = self.g.cast_window().unwrap().card;
                    self.g.legal_actions_of_card(player,id).into_iter().find(|a|matches!(a,Action::Cast{choices,..} if choices.targets.is_empty()||choices.targets.iter().flatten().any(|v|*v==self.aim))).unwrap_or(Action::Pass)
                }
                _ => {
                    scenario::default_answer(&self.g)
                        .unwrap_or_else(|| panic!("stopped {:?}", self.g.pending()))
                        .1
                }
            };
            self.play(a);
        }
        panic!("stalled {:?}", self.g.pending())
    }
    fn run(&mut self, a: Action) {
        self.play(a);
        self.until(ready)
    }
    fn phase(&mut self, p: PlayerId, s: Step) {
        self.until(|g| g.active == p && g.step == s && ready(g))
    }
    fn up(&mut self) {
        self.phase(B, Step::Main1);
        self.phase(A, Step::Upkeep)
    }
    fn next(&mut self) {
        self.phase(B, Step::Main1);
        self.phase(A, Step::Main1)
    }
    fn main2(&mut self) {
        self.phase(A, Step::Main2)
    }
    fn end(&mut self) {
        self.phase(A, Step::End)
    }
    fn declare(&mut self, p: PlayerId) {
        self.until(|g| g.active == p && matches!(g.pending(), Decision::DeclareAttackers { .. }))
    }
    fn group(&mut self, ids: &[ObjectId]) {
        self.declare(A);
        self.run(Action::DeclareAttackers {
            attackers: ids.iter().map(|&x| (x, P(B))).collect(),
        })
    }
    fn attack(&mut self, id: ObjectId) {
        self.group(&[id])
    }
    fn hit(&mut self, id: ObjectId) {
        self.attack(id);
        self.main2()
    }
    fn blocks(&mut self, a: ObjectId, b: ObjectId) -> bool {
        self.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }) || g.step == Step::Main2);
        self.g.step != Step::Main2
            && self
                .g
                .clone()
                .submit(B, Action::DeclareBlockers { blocks: vec![(b, a)] })
                .is_ok()
    }
    fn last(&self, mut id: ObjectId) -> ObjectId {
        while let Some(x) = self.g.obj(id).moved_to {
            id = x
        }
        id
    }
    fn zone(&self, id: ObjectId, z: Zone) {
        let x = self.last(id);
        assert_eq!(self.g.obj(x).zone, z, "{}", self.name(x))
    }
    fn cast(&mut self, c: ObjectId) -> ObjectId {
        self.run(Action::cast(c, vec![]));
        self.last(c)
    }
    fn spell(&mut self, c: ObjectId, t: Target) -> ObjectId {
        self.run(Action::cast(c, vec![t]));
        self.last(c)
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
    fn act_if(&mut self, id: ObjectId, pred: impl Fn(&Action) -> bool) {
        let all = self.legal(id);
        let a = all
            .iter()
            .find(|a| pred(a))
            .unwrap_or_else(|| panic!("{} action unavailable {all:?}", self.name(id)))
            .clone();
        self.run(a)
    }
    fn act(&mut self, id: ObjectId) {
        self.act_if(id, |a| matches!(a, Action::Activate { .. }))
    }
    fn index(&mut self, id: ObjectId, i: usize) {
        self.act_if(id, |a| matches!(a,Action::Activate{index,..}if *index==i))
    }
    fn tgt(&mut self, id: ObjectId, t: Target) {
        self.act_if(
            id,
            |a| matches!(a,Action::Activate{choices,..} if choices.targets.iter().flatten().any(|&x|x==t)),
        )
    }
    fn mana(&mut self, id: ObjectId) {
        let a = self
            .g
            .legal_mana_actions(A, &|x| x == id)
            .into_iter()
            .next()
            .expect("mana action");
        self.run(a);
        self.tap(id, true)
    }
    fn land(&mut self, id: ObjectId) {
        self.run(Action::PlayLand {
            card: id,
            back: false,
        })
    }
    fn add(&mut self, db: &mut CardDb, p: PlayerId, n: &str, z: Zone) -> ObjectId {
        let x = self.g.create_card(p, db.get(n).unwrap(), z);
        self.g.refresh();
        x
    }
    fn extra(&mut self, db: &mut CardDb, n: &str) -> ObjectId {
        self.add(db, A, n, Hand)
    }
    fn follow(&mut self, db: &mut CardDb, n: &str) -> ObjectId {
        let c = self.extra(db, n);
        self.cast(c)
    }
    fn target(&mut self, db: &mut CardDb, n: &str, t: Target) -> ObjectId {
        let c = self.extra(db, n);
        self.spell(c, t)
    }
    fn name(&self, id: ObjectId) -> &str {
        &self.g.obj(id).card.name
    }
    fn find(&self, p: PlayerId, n: &str) -> ObjectId {
        *self
            .g
            .battlefield
            .iter()
            .find(|&&x| self.g.obj(x).controller == p && self.name(x) == n)
            .unwrap_or_else(|| panic!("no {n}"))
    }
    fn kind(&self, x: ObjectId, k: &str) -> bool {
        self.g.characteristics(x).types.has_subtype(k)
    }
    fn kw(&self, x: ObjectId, k: &str) -> bool {
        self.g.card_view(x).keywords.iter().any(|w| format!("{w:?}") == k)
    }
    fn has(&self, x: ObjectId, k: &str) {
        assert!(self.kw(x, k), "{k} missing {:?}", self.g.card_view(x))
    }
    fn pt(&self, x: ObjectId, p: i32, t: i32) {
        assert!(self.g.battlefield.contains(&x));
        let v = self.g.card_view(x);
        assert_eq!((v.power, v.toughness), (Some(p), Some(t)), "{}", v.name)
    }
    fn tap(&self, x: ObjectId, on: bool) {
        assert!(self.g.battlefield.contains(&x));
        assert_eq!(self.g.obj(x).tapped, on)
    }
    fn ctr(&self, x: ObjectId, v: i32) {
        assert!(self.g.battlefield.contains(&x));
        assert_eq!(
            self.g.obj(x).counters.values().sum::<i32>(),
            v,
            "{}",
            self.name(x)
        )
    }
    fn pc(&self, p: PlayerId) -> i32 {
        self.g.player(p).counters.values().sum()
    }
    fn hp(&self, p: PlayerId) -> i32 {
        self.g.player(p).life
    }
    fn life(&self, a: i32, b: i32) {
        assert_eq!((self.hp(A), self.hp(B)), (a, b))
    }
    fn hand(&self, p: PlayerId) -> usize {
        self.g.player(p).hand.len()
    }
    fn tokens_of(&self, p: PlayerId, k: &str, n: usize) -> Vec<ObjectId> {
        let v = self
            .g
            .battlefield
            .iter()
            .copied()
            .filter(|&x| {
                self.g.obj(x).controller == p && self.g.obj(x).token && (k.is_empty() || self.kind(x, k))
            })
            .collect::<Vec<_>>();
        assert_eq!(v.len(), n, "{p:?} {k} tokens");
        v
    }
    fn tokens(&self, k: &str, n: usize) -> Vec<ObjectId> {
        self.tokens_of(A, k, n)
    }
    fn token(&self, k: &str, p: i32, t: i32) -> ObjectId {
        let x = self.tokens(k, 1)[0];
        self.pt(x, p, t);
        x
    }
    fn land_taps(&self) -> usize {
        self.g
            .battlefield
            .iter()
            .filter(|&&id| {
                self.g.obj(id).controller == A
                    && self.g.obj(id).tapped
                    && self
                        .g
                        .characteristics(id)
                        .types
                        .has(mtg_engine::card::CardType::Land)
            })
            .count()
    }

    fn top(&self, p: PlayerId) -> ObjectId {
        *self.g.player(p).library.last().unwrap()
    }
    fn grave(&self, p: PlayerId) -> usize {
        self.g.player(p).graveyard.len()
    }
    fn tapped(&self, p: PlayerId) -> usize {
        self.g
            .battlefield
            .iter()
            .filter(|&&x| self.g.obj(x).controller == p && self.g.obj(x).tapped)
            .count()
    }
    fn play_from(&mut self, x: ObjectId) -> ObjectId {
        self.act_if(x, |a| matches!(a, Action::Cast { .. } | Action::PlayLand { .. }));
        self.last(x)
    }
    fn visible(&self, p: PlayerId) -> bool {
        self.g.view_for(p).seats[0].library_top.is_some()
    }
    fn accessible(&self, x: ObjectId) -> bool {
        self.legal(x).iter().any(|a| matches!(a, Action::Activate { .. }))
    }
    fn level_index(&self, x: ObjectId) -> usize {
        let list = self.g.activated_of(x);
        let mut matches = list
            .iter()
            .enumerate()
            .filter(|(_, a)| a.sorcery_speed)
            .map(|(i, _)| i);
        let i = matches.next().expect("missing sorcery-speed level ability");
        assert!(matches.next().is_none());
        i
    }
    fn grade(&mut self, x: ObjectId, lv: u32) {
        let i = self.level_index(x);
        assert_eq!(self.g.obj(x).form.class_level, lv - 1);
        let start = self.events.len();
        let action = self
            .legal(x)
            .into_iter()
            .find(|a| matches!(a,Action::Activate{index,..} if *index==i))
            .expect("class ability not legal");
        self.play(action);
        assert_eq!(self.g.obj(x).form.class_level, lv - 1);
        assert!(!self.g.stack.is_empty());
        assert!(
            !self.accessible(x),
            "class ability offered while the stack is nonempty"
        );
        self.until(ready);
        assert!(self.events[start..]
            .iter()
            .any(|e| matches!(e,Event::ClassLevelGained{card,level} if *card==x&&*level==lv)));
        assert_eq!(self.g.obj(x).form.class_level, lv);
        if lv == 3 {
            assert!(!self.accessible(x), "unexpected fourth level")
        }
    }
    fn both(&mut self, x: ObjectId) {
        self.grade(x, 2);
        self.grade(x, 3)
    }
    fn level(&self, x: ObjectId) -> i32 {
        self.g
            .obj(x)
            .counters
            .get(&CounterKind::Named("LEVEL".into()))
            .copied()
            .unwrap_or_default()
    }
    fn spell_legal(&self, c: ObjectId, t: Target) -> bool {
        self.g.clone().submit(A, Action::cast(c, vec![t])).is_ok()
    }
    fn spend(&self) -> u32 {
        self.g.player(A).pool.total()
    }
    fn begin(&mut self) {
        self.phase(A, Step::BeginCombat)
    }
}
fn num(v: &Value) -> i32 {
    v.as_i64().unwrap() as i32
}
pub(crate) fn check(g: Game, row: &Value, db: &mut CardDb) {
    check_short_payment(row, db);
    assert_eq!(g.obj(g.player(A).hand[0]).card.name, row["name"]);
    match row["group"].as_str().unwrap() {
        "leveler" => leveler(T::new(g), row, db),
        "prototype" => {
            for proto in [true, false] {
                prototype(T::new(g.clone()), row, db, proto)
            }
        }
        "class" => class(T::new(g), row, db),
        "case" => case(T::new(g), row, db),
        _ => panic!("unrecognized effect group"),
    }
}

fn leveler(mut t: T, r: &Value, db: &mut CardDb) {
    let n = r["name"].as_str().unwrap();
    let bands = &r["bands"];
    let mid = num(&bands[0][0]);
    let high = num(&bands[1][0]);
    let c = t.g.player(A).hand[0];
    let x = t.cast(c);
    t.zone(c, Battlefield);
    let i = t.level_index(x);
    assert_eq!(t.level(x), 0);
    assert_eq!(t.land_taps(), num(&r["mv"]) as usize);
    // Before either band applies the ability is legal only in the main phase.
    let mut combat = t.clone();
    combat.begin();
    assert!(!combat
        .legal(x)
        .iter()
        .any(|a| matches!(a,Action::Activate{index,..}if *index==i)));
    t.next();
    for level in 0..=high {
        if level > 0 {
            let taps = t.tapped(A);
            t.index(x, i);
            assert_eq!(
                t.tapped(A) - taps,
                num(&r["price"]) as usize,
                "level {level} cost"
            );
            assert_eq!(t.level(x), level);
        }
        let v = &bands[(level >= high) as usize];
        if level < mid {
            t.pt(x, num(&r["base"][0]), num(&r["base"][1]))
        } else {
            t.pt(x, num(&v[1]), num(&v[2]))
        }
        if ![0, mid, high].contains(&level) {
            continue;
        }
        let mut s = t.clone();
        let up = level >= mid;
        let max = level >= high;
        let bear = s.find(A, BEAR);
        let bal = s.find(B, BAL);
        let sees = |k: &str, w: bool| assert_eq!(s.kw(x, k), w, "{n} level {level} {k}");
        match n {
            "Beastbreaker of Bala Ged" => sees("Trample", max),
            "Brimstone Mage" if up => {
                s.tgt(x, P(B));
                s.tap(x, true);
                s.life(40, if max { 37 } else { 39 });
            }
            "Caravan Escort" => sees("FirstStrike", max),
            "Coralhelm Commander" => {
                sees("Flying", up);
                let v = if max { 2 } else { 1 };
                s.pt(s.find(A, "Merfolk of the Pearl Trident"), v, v);
                s.pt(bear, 2, 2);
            }
            "Echo Mage" if up => {
                let z = s.extra(db, SH);
                s.play(Action::cast(z, vec![P(B)]));
                s.aim = P(B);
                s.yes = false;
                s.index(x, max as usize);
                s.tap(x, true);
                s.life(40, if max { 34 } else { 36 });
                s.zone(z, Graveyard);
            }
            "Enclave Cryptologist" if up => {
                let h = s.hand(A);
                let grave = s.grave(A);
                s.index(x, max as usize);
                s.tap(x, true);
                assert_eq!(s.hand(A), h + max as usize);
                assert_eq!(s.grave(A), grave + (!max) as usize);
            }
            "Guul Draz Assassin" if up => {
                s.tgt(x, O(bal));
                s.tap(x, true);
                if max {
                    s.zone(bal, Graveyard)
                } else {
                    s.pt(bal, 2, 2);
                    s.phase(B, Step::Main1);
                    s.pt(bal, 4, 4)
                }
            }
            "Hada Spy Patrol" => {
                sees("Shroud", max);
                s.attack(x);
                assert_eq!(s.blocks(x, bal), !up);
            }
            "Halimar Wavewatch" => {
                s.attack(x);
                assert_eq!(s.blocks(x, bal), !max);
            }
            "Hedron-Field Purists" if up => {
                s.target(db, SH, P(A));
                s.target(db, SH, O(bear));
                let loss = if max { 0 } else { 1 };
                s.life(40 - loss, 40);
                s.pt(bear, 2, 2);
                assert_eq!(s.g.obj(bear).damage, loss);
            }
            "Hexdrinker" => {
                let sh = s.extra(db, SH);
                assert_eq!(s.spell_legal(sh, O(x)), !up);
                s.attack(x);
                assert_eq!(s.blocks(x, bal), !max);
            }
            "Ikiral Outrider" => {
                sees("Vigilance", up);
                s.attack(x);
                s.tap(x, !up);
            }
            "Joraga Treespeaker" if up => {
                s.mana(x);
                assert_eq!(s.spend(), 2);
                if max {
                    let elf = s.find(A, "Llanowar Elves");
                    let act =
                        s.g.legal_mana_actions(A, &|k| k == elf)
                            .into_iter()
                            .find(|a| matches!(a, Action::ActivateMana { index: 1, .. }))
                            .expect("other elf should gain GG");
                    s.run(act);
                    s.tap(elf, true);
                    assert_eq!(s.spend(), 4)
                }
            }
            "Kabira Vindicator" => {
                let v = if max {
                    4
                } else if up {
                    3
                } else {
                    2
                };
                s.pt(bear, v, v);
                s.pt(bal, 4, 4)
            }
            "Kargan Dragonlord" => {
                sees("Flying", up);
                sees("Trample", max);
                if max {
                    s.act_if(x, |a| matches!(a,Action::Activate{index,..} if *index!=i));
                    s.pt(x, 9, 8);
                    s.phase(B, Step::Main1);
                    s.pt(x, 8, 8)
                }
            }
            "Kazandu Tuskcaller" if up => {
                s.act_if(x, |a| matches!(a,Action::Activate{index,..} if *index!=i));
                s.tap(x, true);
                for k in s.tokens("Elephant", if max { 2 } else { 1 }) {
                    s.pt(k, 3, 3)
                }
            }
            "Knight of Cliffhaven" => {
                sees("Flying", up);
                sees("Vigilance", max);
            }
            "Lighthouse Chronologist" if max => {
                s.next();
                let turn = s.g.turn;
                s.end();
                s.until(|g| g.step == Step::Main1 && ready(g));
                assert_eq!(s.g.turn, turn + 1);
                assert_eq!(s.g.active, A);
            }
            "Lord of Shatterskull Pass" => {
                let wing = s.find(B, DRAKE);
                s.attack(x);
                for k in [bal, wing] {
                    s.zone(k, if max { Graveyard } else { Battlefield })
                }
                s.zone(bear, Battlefield);
            }
            "Nirkana Cutthroat" => {
                sees("Deathtouch", up);
                sees("FirstStrike", max)
            }
            "Null Champion" if max => {
                s.act_if(x, |a| matches!(a,Action::Activate{index,..} if *index!=i));
                assert_eq!(s.g.obj(x).regen_shields, 1);
                s.target(db, "Murder", O(x));
                s.tap(x, true);
                assert_eq!(s.g.obj(x).regen_shields, 0)
            }
            "Skywatcher Adept" => sees("Flying", up),
            "Student of Warfare" => {
                sees("FirstStrike", up && !max);
                sees("DoubleStrike", max)
            }
            "Transcendent Master" => {
                sees("Lifelink", up);
                sees("Indestructible", max);
                if max {
                    s.target(db, "Murder", O(x));
                    s.hit(x);
                    s.life(49, 31)
                }
            }
            "Zulaport Enforcer" => {
                let black = s.find(B, "Walking Corpse");
                s.attack(x);
                assert_eq!(s.blocks(x, bal), !max);
                assert!(s.blocks(x, black))
            }
            "Brimstone Mage"
            | "Echo Mage"
            | "Enclave Cryptologist"
            | "Guul Draz Assassin"
            | "Hedron-Field Purists"
            | "Joraga Treespeaker"
            | "Kazandu Tuskcaller"
            | "Lighthouse Chronologist"
            | "Null Champion" => {}
            _ => panic!("unhandled leveler {n}"),
        }
    }
}

fn prototype(mut t: T, r: &Value, db: &mut CardDb, proto: bool) {
    let n = r["name"].as_str().unwrap();
    let c = t.g.player(A).hand[0];
    let (mv, p, d) = if proto {
        (num(&r["proto"][0]), num(&r["proto"][1]), num(&r["proto"][2]))
    } else {
        (num(&r["mv"]), num(&r["base"][0]), num(&r["base"][1]))
    };
    let alt = proto.then_some(AltCast::Prototype);
    let a = t
        .legal(c)
        .into_iter()
        .find(|a| matches!(a,Action::Cast{choices,..} if choices.alt==alt))
        .expect("both prototype and normal casting should be legal");
    let check = |g: &Game, x: ObjectId| {
        assert_eq!(g.mana_value_of(x), mv as u32);
        let def = &g.obj(x).def;
        assert_eq!(def.pt, Some((p, d)));
        let expected = if proto {
            vec![mtg_engine::mana::Color::from_symbol(r["proto"][3].as_str().unwrap()).unwrap()]
        } else {
            vec![]
        };
        assert_eq!(def.colors, expected);
    };
    let top = t.top(A);
    let enemy = t.find(B, DRAKE);
    if n == "Arcane Proxy" {
        t.aim = O(t.g.player(A).graveyard[0])
    }
    if n == "Warzone Duplicator" {
        t.aim = O(enemy)
    }
    if n == "Woodcaller Automaton" {
        t.aim = O(t.find(A, "Forest"))
    }
    if n == "Hulking Metamorph" {
        t.pref = DRAKE
    }
    t.play(a);
    let stack = t.last(c);
    assert_eq!(t.g.obj(stack).zone, Zone::Stack);
    check(&t.g, stack);
    assert_eq!(t.land_taps(), mv as usize);
    if n == "Spotter Thopter" {
        t.until(|g| {
            matches!(
                g.pending(),
                Decision::Arrange {
                    purpose: Purpose::Scry,
                    ..
                }
            ) || ready(g)
        });
        let Decision::Arrange {
            cards,
            purpose: Purpose::Scry,
            ..
        } = t.g.pending()
        else {
            panic!("missing scry")
        };
        assert_eq!(cards.len(), p as usize);
        assert_eq!(cards[0], top);
        t.play(Action::Arrange {
            piles: vec![vec![], cards],
        });
    }
    if n == "Arcane Proxy" {
        t.until(|g| {
            matches!(g.pending(), Decision::PickTargets { .. }) || g.cast_window().is_some() || ready(g)
        });
        let Decision::PickTargets { options, purpose, .. } = t.g.pending() else {
            panic!("missing copy or spell target")
        };
        if proto {
            assert_eq!(purpose, Purpose::CastTargets);
            t.aim = P(B);
            assert!(options.contains(&t.aim));
        } else {
            assert_eq!(purpose, Purpose::TriggerTargets);
            assert_eq!(options.len(), 2);
            assert!(options.contains(&t.aim));
        }
        t.play(Action::PickTargets { targets: vec![t.aim] });
        t.aim = P(B);
    }
    if n == "Hulking Metamorph" {
        t.until(|g| matches!(g.pending(), Decision::PickCards { .. }) || ready(g));
        let Decision::PickCards { player, options, .. } = t.g.pending() else {
            panic!("missing copy model choice")
        };
        let incoming = t.last(c);
        let drake = t.find(A, DRAKE);
        let mem = t.find(A, MEM);
        assert_eq!(options.len(), 2, "only other friendly models are legal");
        assert!(options.contains(&drake) && options.contains(&mem));
        for illegal in [incoming, enemy] {
            assert!(!options.contains(&illegal));
            assert!(t
                .g
                .clone()
                .submit(player, Action::PickCards { cards: vec![illegal] })
                .is_err());
        }
        t.play(Action::PickCards { cards: vec![drake] });
    }
    t.until(ready);
    let x = t.last(c);
    t.zone(c, Battlefield);
    t.pt(x, p, d);
    if n != "Hulking Metamorph" {
        check(&t.g, x)
    }
    if proto {
        let mut bounce = t.clone();
        if n == "Warzone Duplicator" {
            bounce.next()
        }
        bounce.target(db, "Unsummon", O(x));
        bounce.zone(c, Hand);
        let returned = bounce.last(c);
        let def = &bounce.g.obj(returned).def;
        assert_eq!(bounce.g.mana_value_of(returned), num(&r["mv"]) as u32);
        assert_eq!(def.pt, Some((num(&r["base"][0]), num(&r["base"][1]))));
        assert!(def.colors.is_empty(), "prototype should revert on leaving play");
    }
    match n {
        "Arcane Proxy" => {
            t.life(40, 38);
            assert_eq!(t.g.player(A).exile.len(), 1);
            assert_eq!(t.name(t.g.player(A).exile[0]), SH);
            assert_eq!(t.land_taps(), mv as usize);
        }
        "Autonomous Assembler" => {
            t.has(x, "Vigilance");
            assert!(!t.accessible(x));
            t.next();
            t.tgt(x, O(x));
            t.ctr(x, 1);
            t.pt(x, p + 1, d + 1);
            t.tap(x, true);
        }
        "Boulderbranch Golem" => t.life(40 + p, 40),
        "Combat Thresher" => {
            t.has(x, "DoubleStrike");
            t.zone(top, Hand);
            t.next();
            t.hit(x);
            t.life(40, 40 - p * 2)
        }
        "Cradle Clearcutter" => {
            t.next();
            t.mana(x);
            assert_eq!(t.g.player(A).pool.count(4), p as u32)
        }
        "Depth Charge Colossus" => {
            t.next();
            t.hit(x);
            t.next();
            t.tap(x, true);
            t.act(x);
            t.tap(x, false);
            assert_eq!(t.land_taps(), 3)
        }
        "Fallaji Dragon Engine" => {
            t.has(x, "Flying");
            t.act(x);
            t.pt(x, p + 1, d);
            t.phase(B, Step::Main1);
            t.pt(x, p, d)
        }
        "Forgefire Automaton" => {
            let id = t.g.player(A).graveyard[0];
            t.aim = O(id);
            t.next();
            let creature = t.last(id);
            t.pt(creature, p, 2);
            let back = t.extra(db, "Unsummon");
            t.spell(back, O(creature));
            t.zone(id, Hand);
            let again = t.cast(t.last(id));
            t.pt(again, p, 2);
        }
        "Hulking Metamorph" => {
            t.has(x, "Flying");
            assert!(t.g.characteristics(x).types.has(CardType::Artifact));
            assert_eq!(t.g.card_view(x).name, DRAKE)
        }
        "Iron-Craw Crusher" => {
            t.next();
            t.aim = O(x);
            t.attack(x);
            t.pt(x, p * 2, d);
            t.phase(B, Step::Main1);
            t.pt(x, p, d)
        }
        "Phyrexian Fleshgorger" => {
            t.has(x, "Menace");
            t.has(x, "Lifelink");
            let z = t.add(db, B, SH, Hand);
            t.add(db, B, "Mountain", Battlefield);
            t.phase(B, Step::Main1);
            let mut refuse = t.clone();
            refuse.yes = false;
            refuse.spell(z, O(x));
            refuse.life(40, 40);
            assert_eq!(refuse.g.obj(x).damage, 0);
            refuse.zone(z, Graveyard);
            t.spell(z, O(x));
            t.life(40, 40 - p);
            assert_eq!(t.g.obj(x).damage, 2);
            t.phase(A, Step::Main1);
            t.hit(x);
            t.life(40 + p, 40 - p * 2)
        }
        "Rootwire Amalgam" => {
            t.act(x);
            t.zone(c, Graveyard);
            let token = t.token("Golem", 3 * p, 3 * p);
            t.has(token, "Haste");
            t.phase(B, Step::Main1);
            assert!(!t.kw(token, "Haste"))
        }
        "Skitterbeam Battalion" => {
            let mut group = t.tokens("", 2);
            group.push(x);
            for &k in &group {
                t.pt(k, p, d);
                t.has(k, "Trample");
                t.has(k, "Haste");
                check(&t.g, k)
            }
            t.group(&group);
            t.main2();
            t.life(40, 40 - 3 * p)
        }
        "Spotter Thopter" => {
            t.has(x, "Flying");
            assert_ne!(t.top(A), top);
            assert!(t.g.player(A).library[..p as usize].contains(&top))
        }
        "Steel Seraph" => {
            let bear = t.find(A, BEAR);
            t.aim = O(bear);
            for (i, k) in ["Flying", "Vigilance", "Lifelink"].iter().enumerate() {
                let mut s = t.clone();
                s.mode = i;
                s.begin();
                s.has(bear, k);
                s.phase(B, Step::Main1);
                assert!(!s.kw(bear, k));
            }
        }
        "Warzone Duplicator" => {
            t.zone(enemy, Hand);
            assert_eq!(t.hand(A), 1);
            let dup = t.g.player(A).hand[0];
            assert_eq!(t.name(dup), DRAKE);
            assert_ne!(dup, t.last(enemy));
            assert_eq!(t.g.obj(dup).owner, A);
            let blue = t.find(A, "Island");
            if !t.g.obj(blue).tapped {
                t.mana(blue);
                t.main2()
            }
            t.tap(blue, true);
            assert_eq!(t.spend(), 0);
            let ordinary = t.extra(db, DRAKE);
            assert!(!t.can(ordinary));
            assert!(t.can(dup));
            let card = t.cast(dup);
            t.has(card, "Flying");
            t.pt(card, 2, 2)
        }
        "Woodcaller Automaton" => {
            let land = t.find(A, "Forest");
            t.pt(land, p, d);
            t.tap(land, false);
            t.has(land, "Haste");
            assert!(t.kind(land, "Treefolk"));
            assert!(t.g.characteristics(land).types.has(CardType::Land));
        }
        _ => panic!("unhandled prototype {n}"),
    }
}

impl T {
    fn solves(&self, x: ObjectId) -> usize {
        self.events
            .iter()
            .filter(|e| {
                matches!(e,Event::Mechanic{
       what:mtg_engine::card::trigger::modes::Mechanic::CaseSolved,player:A,card:Some(k),..
    }if *k==x)
            })
            .count()
    }
    fn solve(&mut self, x: ObjectId) {
        assert_eq!(self.solves(x), 0);
        self.end();
        assert_eq!(self.solves(x), 1);
    }
    fn missing(&self, x: ObjectId) {
        let mut t = self.clone();
        t.end();
        assert_eq!(t.solves(x), 0);
        assert!(!t.accessible(x));
    }
}
fn case(mut t: T, r: &Value, db: &mut CardDb) {
    const F: &str = "Fblthp, the Lost";
    let n = r["name"].as_str().unwrap().strip_prefix("Case of the ").unwrap();
    let c = t.g.player(A).hand[0];
    let bear = t.find(A, BEAR);
    let bal = t.find(B, BAL);
    let drake = t.find(B, DRAKE);
    match n {
        "Burning Masks" | "Gateway Express" | "Market Melee" => t.aim = O(bal),
        "Gorgon's Kiss" => {
            t.target(db, SH, O(bal));
            t.aim = O(bal);
        }
        "Lost Witness" => assert!(t.g.card_library.as_ref().is_some_and(|lib| lib.get(F).is_some())),
        "Trampled Garden" => {
            t.all = true;
            t.aim = O(bear)
        }
        "Shattered Pact" => t.pref = "Forest",
        _ => {}
    }
    // Remove one qualifying input in a separate game for cases otherwise
    // immediately solvable from this fixture (including their own ETB).
    let missing = match n {
        "Filched Falcon" => Some("Ornithopter"),
        "Lost Witness" => Some(F),
        "Pilfered Proof" => Some("Novice Inspector"),
        "Shattered Pact" => Some("Niv-Mizzet Reborn"),
        "Trampled Garden" => Some(BAL),
        _ => None,
    };
    if missing.is_some() || n == "Shifting Visage" {
        let mut f = r["fixture"].clone();
        let a = &mut f["players"][0];
        if let Some(card) = missing {
            let v = a["battlefield"].as_array_mut().unwrap();
            v.remove(v.iter().position(|x| x == card).unwrap());
        } else {
            a["graveyard"].as_array_mut().unwrap().pop();
        }
        let mut g = scenario::build(db, &serde_json::from_value(f).unwrap()).unwrap();
        if let Some(lib) = t.g.card_library.clone() {
            g.set_card_library(lib)
        }
        let mut neg = T::new(g);
        let case = neg.cast(neg.g.player(A).hand[0]);
        neg.zone(case, Battlefield);
        if n == "Pilfered Proof" {
            neg.follow(db, "Novice Inspector");
        }
        neg.missing(case);
    }
    let x = t.cast(c);
    t.zone(c, Battlefield);
    assert!(!t.accessible(x), "unsolved ability should be unavailable");
    match n {
        "Burning Masks" => {
            assert_eq!(t.g.obj(bal).damage, 3);
            t.target(db, SH, P(B));
            t.missing(x);
            t.target(db, SH, P(B));
            t.solve(x);
            t.pref = "Lightning Bolt";
            t.act(x);
            t.zone(x, Graveyard);
            let ex = t.g.player(A).exile.clone();
            assert_eq!(ex.len(), 3);
            let playable = ex.into_iter().filter(|&k| t.can(k)).collect::<Vec<_>>();
            assert_eq!(playable.len(), 1);
            let k = playable[0];
            assert_eq!(t.name(k), "Lightning Bolt");
            let mut expired = t.clone();
            expired.next();
            assert!(!expired.can(k));
            t.act_if(
                k,
                |a| matches!(a,Action::Cast{choices,..}if choices.targets==vec![vec![P(B)]]),
            );
            t.life(40, 33);
        }
        "Crimson Pulse" => {
            assert_eq!(t.grave(A), 1);
            assert_eq!(t.hand(A), 2);
            t.missing(x);
            for k in t.g.player(A).hand.clone() {
                assert_eq!(t.name(k), MEM);
                t.cast(k);
            }
            t.solve(x);
            let z = t.extra(db, SH);
            t.up();
            t.zone(z, Graveyard);
            assert_eq!(t.hand(A), 2);
        }
        "Filched Falcon" => {
            let k = t.tokens("Clue", 1)[0];
            t.solve(x);
            t.tgt(x, O(k));
            t.zone(x, Graveyard);
            t.ctr(k, 4);
            t.pt(k, 4, 4);
            t.has(k, "Flying");
            assert!(t.kind(k, "Bird"));
            assert!(t.kind(k, "Clue"));
        }
        "Gateway Express" => {
            assert_eq!(t.g.obj(bal).damage, 3);
            let mem = t.find(A, MEM);
            let wing = t.find(A, DRAKE);
            let mut s = t.clone();
            s.group(&[bear, mem]);
            s.missing(x);
            t.group(&[bear, mem, wing]);
            t.pt(bear, 2, 2);
            t.solve(x);
            t.pt(bear, 3, 2);
            t.pt(mem, 2, 1);
            t.pt(wing, 3, 2);
            t.pt(drake, 2, 2);
        }
        "Gorgon's Kiss" => {
            t.zone(bal, Graveyard);
            t.target(db, SH, O(drake));
            t.missing(x);
            t.target(db, SH, O(t.find(A, MEM)));
            t.solve(x);
            t.pt(x, 4, 4);
            assert!(t.kind(x, "Gorgon"));
            t.has(x, "Lifelink");
            t.has(x, "Deathtouch");
        }
        "Locked Hothouse" => {
            assert_eq!(t.g.land_plays_limit(A), 2);
            assert!(!t.visible(A));
            let h = t.g.player(A).hand.clone();
            t.land(h[0]);
            t.missing(x);
            t.land(h[1]);
            assert!(!t.can(h[2]));
            t.solve(x);
            assert!(t.visible(A));
            assert!(!t.visible(B));
            t.next();
            for ty in [BEAR, "Forest", DRAKE] {
                let k = t.top(A);
                assert_eq!(t.name(k), ty);
                t.play_from(k);
                t.zone(k, Battlefield)
            }
            assert!(!t.can(t.top(A)));
        }
        "Lost Witness" => {
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.g.player(A).library.len(), 21);
            let player = t.g.player(A);
            assert_eq!(
                player
                    .library
                    .iter()
                    .chain(&player.hand)
                    .filter(|&&k| t.name(k) == F)
                    .count(),
                4
            );
            assert!(!t.visible(A));
            t.solve(x);
            assert!(t.visible(A));
            assert!(!t.visible(B));
            t.next();
            let k = t.top(A);
            t.play_from(k);
            t.zone(k, Battlefield);
        }
        "Market Melee" => {
            assert_eq!(t.g.obj(bal).damage, 1);
            let ally = t.find(A, BAL);
            t.target(db, SH, O(ally));
            t.missing(x);
            t.target(db, "Gut Shot", O(bear));
            t.solve(x);
            t.next();
            assert_eq!(t.g.obj(bear).damage, 1);
            assert_eq!(t.g.obj(ally).damage, 2);
            assert_eq!(t.g.obj(bal).damage, 1);
            t.aim = P(B);
            t.group(&[ally, bear]);
            assert_eq!(t.hp(B), 38);
            t.end();
            assert_eq!(t.solves(x), 1);
        }
        "Pilfered Proof" => {
            let detective = t.follow(db, "Novice Inspector");
            t.ctr(detective, 1);
            t.pt(detective, 2, 3);
            t.tokens("Clue", 1);
            t.solve(x);
            t.next();
            t.follow(db, "Raise the Alarm");
            t.tokens("Clue", 2);
            t.tokens("Soldier", 2);
        }
        "Ransacked Lab" => {
            let taps = t.land_taps();
            t.follow(db, "Divination");
            assert_eq!(t.land_taps(), taps + 2);
            for _ in 0..2 {
                t.target(db, SH, P(B));
            }
            t.missing(x);
            t.target(db, SH, P(B));
            t.solve(x);
            let top = t.top(A);
            t.target(db, SH, P(B));
            t.zone(top, Hand);
            t.life(40, 32);
        }
        "Shattered Pact" => {
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.name(t.g.player(A).hand[0]), "Forest");
            t.solve(x);
            t.next();
            t.aim = O(bear);
            t.begin();
            for k in ["Flying", "DoubleStrike", "Vigilance"] {
                t.has(bear, k)
            }
            t.phase(B, Step::Main1);
            for k in ["Flying", "DoubleStrike", "Vigilance"] {
                assert!(!t.kw(bear, k))
            }
        }
        "Shifting Visage" => {
            t.solve(x);
            let z = t.top(A);
            t.next();
            t.zone(z, Graveyard);
            let k = t.follow(db, BEAR);
            t.pt(k, 2, 2);
            let copy = t.token("Bear", 2, 2);
            assert_ne!(k, copy);
        }
        "Stashed Skeleton" => {
            let k = t.token("Skeleton", 2, 1);
            t.has(k, "Menace");
            t.missing(x);
            t.target(db, SH, O(k));
            t.tokens("Skeleton", 0);
            t.solve(x);
            assert!(!t.accessible(x));
            t.next();
            t.pref = DRAKE;
            let h = t.hand(A);
            t.act(x);
            t.zone(x, Graveyard);
            assert_eq!(t.hand(A), h + 1);
            assert_eq!(t.name(*t.g.player(A).hand.last().unwrap()), DRAKE);
        }
        "Trampled Garden" => {
            let ally = t.find(A, BAL);
            t.ctr(bear, 1);
            t.ctr(ally, 1);
            t.solve(x);
            t.next();
            t.all = false;
            t.attack(bear);
            t.ctr(bear, 2);
            t.pt(bear, 4, 4);
            t.has(bear, "Trample");
            t.phase(B, Step::Main1);
            assert!(!t.kw(bear, "Trample"));
        }
        "Uneaten Feast" => {
            for _ in 0..4 {
                t.follow(db, MEM);
            }
            t.life(44, 40);
            t.missing(x);
            t.follow(db, MEM);
            t.life(45, 40);
            t.solve(x);
            let h = t.g.player(A).graveyard.clone();
            t.next();
            assert!(!t.can(h[0]));
            t.act(x);
            t.zone(x, Graveyard);
            t.play_from(h[0]);
            t.zone(h[0], Battlefield);
            assert!(t.can(h[1]));
            t.next();
            assert!(!t.can(h[1]));
        }
        _ => panic!("unhandled case {n}"),
    }
}

fn class(mut t: T, r: &Value, db: &mut CardDb) {
    let name = r["name"].as_str().unwrap();
    let c = t.g.player(A).hand[0];
    let bear = t.find(A, BEAR);
    let mem = t.find(A, MEM);
    let bal = t.find(B, BAL);
    t.aim = O(bear);
    if name == "Hunter's Talent" {
        t.aim = O(t.find(A, BAL))
    }
    let x = t.cast(c);
    t.zone(c, Battlefield);
    assert_eq!(t.g.obj(x).form.class_level, 1);
    let mut upgrade = t.clone();
    upgrade.begin();
    assert!(!upgrade.accessible(x));
    let mut basic = t.clone();
    for lv in [2, 3] {
        let before = basic.events.len();
        basic.grade(x, lv);
        let paid = basic.events[before..]
            .iter()
            .filter_map(|e| {
                if let Event::ManaExpended { player: A, from, to } = e {
                    Some(*to - *from)
                } else {
                    None
                }
            })
            .sum::<u32>();
        assert_eq!(
            paid,
            num(&r["prices"][(lv - 2) as usize]) as u32,
            "actual level cost"
        );
    }
    match name {
        "Advanced Floral Invocations" => {
            let k = t.g.player(A).graveyard[0];
            assert!(!t.can(k));
            t.grade(x, 2);
            t.land(t.g.player(A).hand[0]);
            assert_eq!(t.grave(A), 4);
            assert!(!t.can(k));
            t.grade(x, 3);
            let y = t.play_from(k);
            t.pt(y, 3, 3);
            t.ctr(y, 1);
            t.target(db, "Murder", O(y));
            t.zone(y, Exile);
            t.next();
            let z =
                t.g.player(A)
                    .graveyard
                    .iter()
                    .copied()
                    .find(|&id| t.name(id) == "Forest")
                    .unwrap();
            t.play_from(z);
            t.zone(z, Battlefield);
        }
        "Advanced Reconstruction" => {
            let mut s = basic;
            s.next();
            let player = s.g.player(A);
            assert_eq!(player.exile.len(), 1);
            let z = player.exile[0];
            assert_eq!(s.name(z), DRAKE);
            s.life(40, 38);
            let mut decline = s.clone();
            decline.phase(B, Step::Main1);
            decline.phase(A, Step::Main1);
            assert!(!decline.can(z));
            s.play_from(z);
            s.zone(z, Battlefield);
            assert_eq!(s.land_taps(), 1)
        }
        "Alchemist's Talent" => {
            let gold = t.tokens("Treasure", 2);
            for k in &gold {
                t.tap(*k, true)
            }
            t = basic;
            t.next();
            t.tap(gold[0], false);
            let mana =
                t.g.legal_mana_actions(A, &|k| k == gold[0])
                    .into_iter()
                    .find(|a| {
                        matches!(
                            a,
                            Action::ActivateMana {
                                index: 1,
                                color: Some(mtg_engine::mana::Color::G),
                                ..
                            }
                        )
                    })
                    .expect("generated double treasure mana");
            t.run(mana);
            assert_eq!(t.spend(), 2);
            t.tokens("Treasure", 1);
            t.follow(db, BEAR);
            assert_eq!(t.spend(), 0);
            t.life(40, 38);
            t.follow(db, MEM);
            t.life(40, 38);
        }
        "Artificer Class" => {
            t.grade(x, 2);
            assert_eq!(t.hand(A), 1);
            let art = t.g.player(A).hand[0];
            assert_eq!(t.name(art), "Bronze Sable");
            let taps = t.land_taps();
            let y = t.cast(art);
            assert_eq!(t.land_taps(), taps + 1);
            t.follow(db, "Bronze Sable");
            assert_eq!(t.land_taps(), taps + 3);
            t.grade(x, 3);
            t.aim = O(y);
            t.end();
            t.token("Sable", 2, 1);
        }
        "Artist's Talent" => {
            let z = t.g.player(A).hand[0];
            let top = t.top(A);
            t = basic;
            t.target(db, SH, P(B));
            t.life(40, 36);
            t.zone(z, Graveyard);
            t.zone(top, Hand);
            t.yes = false;
            let taps = t.land_taps();
            t.follow(db, "Divination");
            assert_eq!(t.land_taps(), taps + 2);
            t.zone(top, Hand);
            t.target(db, SH, O(bal));
            t.zone(bal, Graveyard);
            t.hit(bear);
            t.life(40, 34);
        }
        "Bandit's Talent" => {
            assert_eq!(t.hand(B), 0);
            assert_eq!(t.grave(B), 2);
            t = basic;
            t.next();
            t.life(40, 38);
            assert_eq!(t.hand(A), 2);
        }
        "Barbarian Class" => {
            t = basic;
            t.has(bear, "Haste");
            let k = t.follow(db, "Contact Other Plane");
            t.zone(k, Graveyard);
            t.pt(bear, 4, 2);
            t.has(bear, "Menace");
            let rolls = t
                .events
                .iter()
                .filter_map(|e| {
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
                .collect::<Vec<_>>();
            assert_eq!(rolls.len(), 2);
            assert_ne!(rolls[0], rolls[1]);
            let kept = *rolls.iter().max().unwrap();
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e,Event::DiceBatch{player:A,sides:20,results}if results==&[kept])));
            t.phase(B, Step::Main1);
            t.pt(bear, 2, 2);
            assert!(!t.kw(bear, "Menace"));
        }
        "Bard Class" => {
            t = basic;
            let taps = t.land_taps();
            let k = t.follow(db, "Radha, Heir to Keld");
            t.ctr(k, 1);
            t.pt(k, 3, 3);
            assert_eq!(t.land_taps(), taps);
            let ex = t.g.player(A).exile.clone();
            assert_eq!(ex.len(), 2);
            assert!(ex.iter().all(|&id| t.can(id)));
            t.play_from(ex[0]);
            t.zone(ex[0], Battlefield);
            t.next();
            assert!(!t.can(ex[1]));
        }
        "Blacksmith's Talent" => {
            let k = t.tokens("Equipment", 1)[0];
            assert_eq!(t.g.obj(k).attached_to, None);
            let mut equip = t.clone();
            let cost = equip.land_taps();
            equip.tgt(k, O(bear));
            assert_eq!(equip.land_taps(), cost + 2);
            equip.pt(bear, 3, 3);
            t = basic;
            t.begin();
            assert_eq!(t.g.obj(k).attached_to, Some(bear));
            t.pt(bear, 3, 3);
            t.has(bear, "DoubleStrike");
            t.has(bear, "Haste");
            t.phase(B, Step::Main1);
            assert!(!t.kw(bear, "DoubleStrike"));
            assert!(!t.kw(bear, "Haste"));
        }
        "Builder's Talent" => {
            let wall = t.token("Wall", 0, 4);
            t.has(wall, "Defender");
            let item = t.g.player(A).graveyard[0];
            t = basic;
            t.zone(item, Battlefield);
            t.ctr(bear, 1);
            t.pt(bear, 3, 3);
            t.ctr(wall, 0);
        }
        "Caretaker's Talent" => {
            let top = t.top(A);
            t.follow(db, "Raise the Alarm");
            t.zone(top, Hand);
            assert_eq!(t.hand(A), 1);
            let k = t.tokens("Soldier", 2)[0];
            t.aim = O(k);
            t.both(x);
            assert_eq!(t.hand(A), 1);
            for k in t.tokens("Soldier", 3) {
                t.pt(k, 3, 3)
            }
            t.pt(bear, 2, 2);
        }
        "Cleric Class" => {
            let z = t.g.player(A).graveyard[0];
            t = basic;
            t.zone(z, Battlefield);
            t.life(45, 40);
            t.pt(bear, 3, 3);
            t.follow(db, "Revitalize");
            t.life(49, 40);
            t.pt(bear, 4, 4);
        }
        "Cool but Rude" => {
            t.grade(x, 2);
            let z = t.g.player(A).hand[0];
            let top = t.top(A);
            t.hit(bear);
            t.zone(z, Graveyard);
            t.zone(top, Hand);
            t.life(40, 36);
            let lib = t.g.player(A).library.len();
            t.pref = SH;
            t.grade(x, 3);
            assert_eq!(t.g.player(A).library.len(), lib - 1);
            assert_eq!(t.hand(A), 1);
            assert_eq!(t.grave(A), 2);
            t.life(40, 34);
        }
        "Does Machines" => {
            assert_eq!(t.grave(A), 4);
            assert_eq!(t.hand(A), 0);
            t.all = true;
            t.grade(x, 2);
            assert_eq!(t.hand(A), 2);
            assert_eq!(t.grave(A), 2);
            assert!(t
                .g
                .player(A)
                .hand
                .iter()
                .all(|&k| t.g.obj(k).def.types.has(CardType::Artifact)));
            let k = t.find(A, "Short Sword");
            t.aim = O(k);
            t.all = false;
            t.grade(x, 3);
            t.begin();
            t.ctr(k, 3);
            t.pt(k, 3, 3);
            assert!(t.kind(k, "Robot"));
        }
        "Druid Class" => {
            let h = t.g.player(A).hand.clone();
            t.land(h[0]);
            t.life(41, 40);
            assert!(!t.can(h[1]));
            t.grade(x, 2);
            t.land(h[1]);
            assert!(!t.can(h[2]));
            t.life(42, 40);
            let z = t.last(h[0]);
            t.aim = O(z);
            t.grade(x, 3);
            t.has(z, "Haste");
            let size =
                t.g.battlefield
                    .iter()
                    .filter(|&&id| t.g.obj(id).controller == A && t.g.obj(id).def.types.has(CardType::Land))
                    .count() as i32;
            t.pt(z, size, size);
            t.next();
            t.land(h[2]);
            t.pt(z, size + 1, size + 1);
        }
        "Fighter Class" => {
            assert_eq!(t.hand(A), 1);
            let z = t.g.player(A).hand[0];
            assert_eq!(t.name(z), "Short Sword");
            t = basic;
            let k = t.cast(z);
            let taps = t.land_taps();
            t.tgt(k, O(bear));
            assert_eq!(t.land_taps(), taps);
            t.pt(bear, 3, 3);
            t.aim = O(bal);
            t.attack(bear);
            t.until(|g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
            assert!(t
                .g
                .clone()
                .submit(B, Action::DeclareBlockers { blocks: vec![] })
                .is_err());
            assert!(t.blocks(bear, bal));
        }
        "Fisher's Talent" => {
            for (lv, kind, pt) in [(1, "Fish", 1), (2, "Shark", 3), (3, "Octopus", 8)] {
                if lv > 1 {
                    t.grade(x, lv)
                }
                let mut decline = t.clone();
                decline.yes = false;
                decline.up();
                decline.tokens("", 0);
                assert_eq!(decline.hand(A), 1);
                let mut u = t.clone();
                u.up();
                u.token(kind, pt, pt);
                assert_eq!(u.hand(A), 1);
                u.tokens("", 1);
            }
        }
        "Fortune Teller's Talent" => {
            assert!(t.visible(A));
            assert!(!t.visible(B));
            let top = t.top(A);
            assert!(!t.can(top));
            t = basic;
            assert!(t.can(top));
            let taps = t.land_taps();
            t.play_from(top);
            t.zone(top, Battlefield);
            assert_eq!(t.land_taps(), taps + 1);
            t.next();
            assert!(!t.can(t.top(A)));
        }
        _ => class_more(t, basic, db, name, x, bear, mem, bal),
    }
}

fn class_more(
    mut t: T,
    basic: T,
    db: &mut CardDb,
    name: &str,
    x: ObjectId,
    bear: ObjectId,
    mem: ObjectId,
    bal: ObjectId,
) {
    match name {
        "Gossip's Talent" => {
            let top = t.top(A);
            t = basic;
            t.attack(bear);
            assert!(!t.blocks(bear, bal));
            t.main2();
            t.life(40, 38);
            let k = t.last(bear);
            assert_ne!(k, bear);
            t.pt(k, 2, 2);
            t.tap(k, false);
            t.zone(top, Graveyard);
        }
        "Gourmand's Talent" => {
            let second = t.find(A, "Ornithopter");
            let third = t.find(A, "Bronze Sable");
            assert!(t.kind(mem, "Food"));
            t = basic;
            t.act(mem);
            t.life(43, 40);
            t.zone(mem, Graveyard);
            t.tokens("Raccoon", 1);
            t.ctr(bear, 1);
            t.ctr(second, 1);
            t.act(second);
            t.life(46, 40);
            t.tokens("Raccoon", 1);
            t.ctr(bear, 1);
            t.phase(B, Step::Main1);
            assert!(!t.kind(third, "Food"));
        }
        "Hunter's Talent" => {
            let k = t.find(A, BAL);
            t.zone(bal, Graveyard);
            t = basic;
            t.attack(k);
            t.pt(k, 5, 4);
            t.has(k, "Trample");
            t.end();
            assert_eq!(t.hand(A), 1);
        }
        "Innkeeper's Talent" => {
            t = basic;
            t.begin();
            t.ctr(bear, 2);
            t.pt(bear, 4, 4);
            let ward = |x| {
                t.g.card_view(x)
                    .keywords
                    .iter()
                    .any(|w| format!("{w:?}").starts_with("Ward("))
            };
            assert!(ward(bear));
            assert!(!ward(mem));
            t.main2();
            let land = t.extra(db, "Aether Hub");
            t.land(land);
            assert_eq!(t.pc(A), 2);
        }
        "Intermediate Chirography" => {
            let token = t.token("Inkling", 2, 1);
            t.has(token, "Flying");
            t = basic;
            t.target(db, SH, P(A));
            t.target(db, SH, P(A));
            t.life(36, 40);
            t.ctr(bear, 1);
            t.target(db, "Lightning Bolt", O(bear));
            t.zone(bear, Graveyard);
            t.end();
            for k in t.tokens("Inkling", 2) {
                t.has(k, "Flying");
                t.pt(k, 2, 1)
            }
        }
        "Leader's Talent" => {
            t = basic;
            t.hit(bear);
            t.ctr(bear, 1);
            t.target(db, "Unsummon", O(bear));
            t.zone(bear, Hand);
            t.life(42, 37);
            t.ctr(mem, 1);
            t.pt(mem, 2, 2);
        }
        "Monk Class" => {
            t.aim = O(bal);
            t.grade(x, 2);
            t.zone(bal, Hand);
            let taps = t.land_taps();
            t.follow(db, BEAR);
            assert_eq!(t.land_taps(), taps + 1);
            t.grade(x, 3);
            let top = t.top(A);
            t.next();
            t.zone(top, Exile);
            let k = t.last(top);
            assert!(!t.can(k));
            t.follow(db, MEM);
            assert!(t.can(k));
            t.play_from(k);
            t.zone(k, Battlefield);
            assert_eq!(t.land_taps(), 2);
        }
        "Ninja Teen" => {
            let ghost = t.g.player(A).graveyard[0];
            let mut untrained = t.clone();
            untrained.grade(x, 2);
            untrained.attack(bear);
            untrained.phase(A, Step::DeclareBlockers);
            assert!(!untrained.can(ghost));
            t = basic;
            t.pt(bear, 3, 2);
            t.has(bear, "Menace");
            assert!(!t.can(ghost));
            t.attack(bear);
            t.phase(A, Step::DeclareBlockers);
            t.act_if(
                ghost,
                |a| matches!(a,Action::Cast{choices,..} if choices.alt==Some(AltCast::Sneak)),
            );
            t.zone(bear, Hand);
            t.zone(ghost, Battlefield);
            t.pt(t.last(ghost), 3, 2);
            t.tap(t.last(ghost), true);
            t.life(40, 39);
            t.main2();
            t.life(40, 36);
        }
        "Paladin Class" => {
            let z = t.g.player(B).hand[2];
            t = basic;
            t.pt(bear, 3, 3);
            t.pt(mem, 2, 2);
            t.play(Action::Pass);
            assert_eq!(t.g.pending().player(), Some(B));
            t.spell(z, P(A));
            t.life(38, 40);
            assert_eq!(t.tapped(B), 2);
            t.group(&[bear, mem]);
            t.pt(bear, 4, 4);
            t.has(bear, "DoubleStrike");
            t.pt(mem, 2, 2);
            t.main2();
            t.life(38, 30);
        }
        "Party Dude" => {
            t = basic;
            t.tokens("Food", 1);
            let food = t.tokens_of(B, "Food", 1)[0];
            let top = t.top(A);
            t.play(Action::Pass);
            t.act(food);
            t.life(40, 43);
            t.zone(top, Hand);
            t.attack(bear);
            t.pt(bear, 3, 3);
            t.phase(B, Step::Main1);
            t.pt(bear, 2, 2);
        }
        "Ranger Class" => {
            t.token("Wolf", 2, 2);
            t = basic;
            assert!(t.visible(A));
            assert!(!t.visible(B));
            let k = t.top(A);
            t.play_from(k);
            t.zone(k, Battlefield);
            assert!(!t.can(t.top(A)));
            t.attack(bear);
            t.ctr(bear, 1);
        }
        "Rogue Class" => {
            let top = t.top(B);
            t.grade(x, 2);
            t.has(bear, "Menace");
            t.hit(bear);
            t.zone(top, Exile);
            let z = t.last(top);
            let v = t.g.exile_card_view(z, A);
            assert!(v.face_down);
            assert_eq!(v.real_name.as_deref(), Some(BEAR));
            assert_eq!(t.g.exile_card_view(z, B).real_name, None);
            assert!(!t.can(z));
            t.grade(x, 3);
            let k = t.play_from(z);
            t.pt(k, 2, 2);
            assert_eq!(t.g.obj(k).controller, A);
            assert_eq!(t.g.obj(k).owner, B);
        }
        "Scavenger's Talent" => {
            t = basic;
            t.aim = P(B);
            t.target(db, SH, O(mem));
            t.zone(mem, Graveyard);
            let food = t.tokens("Food", 1)[0];
            t.act(food);
            t.life(43, 40);
            assert_eq!(t.grave(B), 2);
            let z = t.g.player(A).graveyard[0];
            t.pref = BAL;
            t.end();
            t.zone(z, Battlefield);
            t.ctr(t.last(z), 1);
            assert_eq!(
                t.g.obj(t.last(z))
                    .counters
                    .get(&CounterKind::Named("FINALITY".into())),
                Some(&1)
            );
            assert_eq!(t.grave(B), 8);
            t.tokens("Food", 0);
            t.zone(x, Battlefield);
        }
        "Sorcerer Class" => {
            assert_eq!(t.grave(A), 2);
            assert_eq!(t.hand(A), 0);
            t.grade(x, 2);
            t.mana(bear);
            assert_eq!(t.spend(), 1);
            let z = t.extra(db, BEAR);
            assert!(!t.g.pool_unit_usable(A, 0, Some(z), None));
            assert!(t.g.pool_unit_usable(A, 0, None, Some((x, t.level_index(x)))));
            t.grade(x, 3);
            assert_eq!(t.spend(), 0);
            t.target(db, SH, P(B));
            t.life(40, 37);
            t.target(db, SH, P(B));
            t.life(40, 33);
        }
        "Stormchaser's Talent" => {
            let first = t.token("Otter", 1, 1);
            t.has(first, "Prowess");
            let z = t.g.player(A).graveyard[0];
            t = basic;
            t.zone(z, Hand);
            t.spell(t.last(z), P(B));
            t.life(40, 38);
            t.pt(first, 2, 2);
            for token in t.tokens("Otter", 2) {
                t.has(token, "Prowess");
                if token != first {
                    t.pt(token, 1, 1)
                }
            }
        }
        "Warlock Class" => {
            t.pref = SH;
            t.grade(x, 2);
            assert_eq!(t.grave(A), 2);
            assert_eq!(t.hand(A), 1);
            let spell = t.g.player(A).hand[0];
            assert_eq!(t.name(spell), SH);
            let mut s = t.clone();
            s.spell(spell, O(mem));
            s.end();
            s.life(40, 39);
            t.grade(x, 3);
            t.spell(spell, P(B));
            t.end();
            t.life(40, 36);
        }
        "Wizard Class" => {
            assert_eq!(t.g.hand_size_limit(A), None);
            assert_eq!(t.g.hand_size_limit(B), Some(7));
            t = basic;
            assert_eq!(t.hand(A), 2);
            t.follow(db, "Divination");
            t.ctr(bear, 2);
            t.pt(bear, 4, 4);
            assert_eq!(t.hand(A), 4);
        }
        _ => panic!("unhandled class {name}"),
    }
}

/// Check both action discovery and server-side rejection on direct submission.
fn check_short_payment(row: &Value, db: &mut CardDb) {
    let n = row["name"].as_str().unwrap();
    let mut f = row["fixture"].clone();
    if row["group"] == "case" {
        return;
    }
    if row["group"] == "prototype" {
        let price = row["proto"][0].as_u64().unwrap() as usize;
        let symbol = row["proto"][3].as_str().unwrap();
        let basic = ["Plains", "Island", "Swamp", "Mountain", "Forest"]["WUBRG".find(symbol).unwrap()];
        for lands in [price - 1, price] {
            f["players"][0]["battlefield"] = json!(vec![basic; lands]);
            let t = T::new(scenario::build(db, &serde_json::from_value(f.clone()).unwrap()).unwrap());
            let card = t.g.player(A).hand[0];
            let ways = t.legal(card);
            for alt in [None, Some(AltCast::Prototype)] {
                let legal = lands == price && alt.is_some();
                assert_eq!(
                    ways.iter()
                        .any(|a| matches!(a,Action::Cast{choices,..}if choices.alt==alt)),
                    legal
                );
                let submit = Action::Cast {
                    card,
                    choices: mtg_engine::Choices {
                        alt,
                        ..Default::default()
                    },
                };
                assert_eq!(t.g.clone().submit(A, submit).is_ok(), legal);
            }
        }
    } else {
        f["players"][0]["battlefield"] = json!([n]);
        f["players"][0]["hand"] = json!([]);
        let mut t = T::new(scenario::build(db, &serde_json::from_value(f).unwrap()).unwrap());
        let source = t.find(A, n);
        let index = t.level_index(source);
        assert!(!t
            .legal(source)
            .iter()
            .any(|a| matches!(a,Action::Activate{index:i,..}if *i==index)));
        assert!(t
            .g
            .submit(
                A,
                Action::Activate {
                    source,
                    index,
                    choices: Default::default()
                }
            )
            .is_err());
        assert!(t.g.stack.is_empty());
        assert_eq!(t.level(source), 0);
    }
}
