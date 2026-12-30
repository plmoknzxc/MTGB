//! Trigger cases: a legal AI cast followed by combat, spell or ability events.
//! The human cast starts separately from the identical pre-event state.
use super::*;
use mtg_engine::{
    card::{CounterKind, Keyword},
    scenario, Step,
};
const BE: &str = "Runeclaw Bear";
const CW: &str = "Storm Crow";
const OP: &str = "Walking Corpse";
// The trigger lane occupies the contiguous, frozen sequence 7384 through 7499.
fn index(row: &Value) -> u64 {
    row["seq"].as_u64().unwrap()
}
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&c| g.obj(c).card.name == n)
        .unwrap_or_else(|| panic!("missing {n}"))
}
fn count(g: &Game, z: &[ObjectId], n: &str) -> usize {
    z.iter().filter(|&&c| g.obj(c).card.name == n).count()
}
fn stat(g: &Game, id: ObjectId) -> (i32, i32) {
    assert!(g.battlefield.contains(&id));
    let v = g.card_view(id);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn plus(g: &Game, id: ObjectId) -> i32 {
    *g.obj(id).counters.get(&CounterKind::P1P1).unwrap_or(&0)
}
fn kw(g: &Game, id: ObjectId, k: Keyword) -> bool {
    g.card_view(id).keywords.contains(&k)
}
fn tok(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&c| {
            g.obj(c).token
                && g.obj(c).controller == A
                && (g.characteristics(c).types.has_subtype(n) || g.obj(c).card.name == n)
        })
        .unwrap_or_else(|| panic!("missing {n} token"))
}
fn ready(g: &Game) -> bool {
    matches!(g.pending(), Decision::Priority { .. })
        && g.stack.is_empty()
        && g.cast_window().is_none()
}
fn submit(g: &mut Game, a: Action) {
    let p = g.pending().player().unwrap();
    g.submit(p, a.clone())
        .unwrap_or_else(|e| panic!("bad {a:?}: {e:?}"));
}
struct Run {
    i: u64,
    target: Option<Target>,

    accept: bool,
    mode: usize,
}
impl Run {
    fn new(i: u64) -> Self {
        Self {
            i,
            target: None,

            accept: true,
            mode: 0,
        }
    }
    fn step(&mut self, g: &mut Game) {
        let p = g.pending().player().unwrap();
        let a = match g.pending() {
            Decision::Arrange { cards, .. } if matches!(self.i, 7407 | 7493) => Action::Arrange {
                piles: vec![vec![], cards],
            },
            Decision::Priority { .. } if g.cast_window().is_some() => g
                .legal_actions(p)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .expect("declined free cast"),
            Decision::Priority { .. } => Action::Pass,
            Decision::DeclareAttackers { .. } | Decision::DeclareBlockers { .. } => {
                scenario::default_answer(g).unwrap().1
            }
            Decision::PickTargets { options, .. }
                if self.target.is_some_and(|v| options.contains(&v)) =>
            {
                Action::PickTargets {
                    targets: vec![self.target.unwrap()],
                }
            }
            Decision::PickCards {
                mut options, max, ..
            } if p == A => {
                let wanted = match self.i {
                    7388 => BA,
                    7389 => "Plains",
                    7487 => BS,
                    7489 => "Pacifism",
                    7398 | 7463 => "Ghost Warden",
                    7406 => WI,
                    _ => "Plains",
                };
                options.sort_by_key(|&x| g.obj(x).card.name != wanted);
                options.truncate(max);
                Action::PickCards { cards: options }
            }
            Decision::PickTargets { options, max, .. } => Action::PickTargets {
                targets: options.into_iter().take(max).collect(),
            },
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::ChooseSticker,
                ..
            } => Action::PickOptions { picks: vec![0] },
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::Conjure,
                options,
                ..
            } => {
                let menu = practice::menu(g, &Selection::default(), false).unwrap();
                assert_eq!(options.len(), if self.i == 7458 { 2 } else { 3 });
                assert_eq!(menu.choices.len(), options.len());
                for (i, (choice, option)) in menu.choices.iter().zip(&options).enumerate() {
                    let mtg_engine::decision::Opt::CardName(name) = option else {
                        panic!("missing card name")
                    };
                    assert_eq!(choice.label, practice::printing(name).zh);
                    assert!(choice.label.chars().any(|c| ('一'..='鿿').contains(&c)));
                    assert!(
                        matches!(&choice.answer,Answer::Submit(Action::PickOptions{picks}) if picks==&[i])
                    );
                }
                let Answer::Submit(action) = &menu.choices[self.mode].answer else {
                    panic!()
                };
                action.clone()
            }
            Decision::PickOptions {
                purpose:
                    mtg_engine::decision::Purpose::TriggerMode | mtg_engine::decision::Purpose::Vote,
                ..
            } => Action::PickOptions {
                picks: vec![self.mode],
            },
            Decision::PickOptions {
                purpose:
                    mtg_engine::decision::Purpose::Optional | mtg_engine::decision::Purpose::PayCost,
                ..
            } => Action::yes(self.accept),

            _ => practice::bot(g, p),
        };
        submit(g, a);
    }
    fn until(&mut self, g: &mut Game, done: impl Fn(&Game) -> bool) {
        for _ in 0..150 {
            if done(g) {
                return;
            }
            self.step(g)
        }
        panic!("stuck {:?}", g.pending())
    }
    fn settle(&mut self, g: &mut Game) {
        self.until(g, ready)
    }
    fn phase(&mut self, g: &mut Game, p: PlayerId, step: Step) {
        self.until(g, |g| ready(g) && g.active == p && g.step == step)
    }
    fn next(&mut self, g: &mut Game) {
        self.phase(g, B, Step::Main1);
        self.phase(g, A, Step::Main1)
    }
    fn attack(&mut self, g: &mut Game, p: PlayerId, ids: &[ObjectId], to: Target) {
        self.until(g, |g| {
            g.active == p && matches!(g.pending(), Decision::DeclareAttackers { .. })
        });
        submit(
            g,
            Action::DeclareAttackers {
                attackers: ids.iter().map(|&id| (id, to)).collect(),
            },
        );
        self.settle(g)
    }
    fn cast(&mut self, g: &mut Game, p: PlayerId, name: &str, target: Option<Target>) {
        if g.pending().player() != Some(p) {
            submit(g, Action::Pass)
        }
        let id = *g
            .player(p)
            .hand
            .iter()
            .find(|&&c| g.obj(c).card.name == name)
            .expect(name);
        submit(g, Action::cast(id, target.into_iter().collect()));
        self.settle(g)
    }
    fn mana(&mut self, g: &mut Game, id: ObjectId) {
        submit(
            g,
            Action::ActivateMana {
                source: id,
                index: 0,
                color: None,
            },
        );
        self.settle(g)
    }
}
const BA: &str = "Rumbling Baloth";
const ME: &str = "Memnite";
const BS: &str = "Bone Saw";
const SH: &str = "Shock";
const CH: &str = "Changeling Outcast";
const SP: &str = "Ashen-Skin Zubera";
const BG: &str = "Battlegrowth";
const GG: &str = "Giant Growth";
const WI: &str = "Fugitive Wizard";
const M: &str = "Murder";
const DV: &str = "Divination";
const PN: &str = "Pacifism";
const DC: &str = "Colossal Dreadmaw";
fn tokens(g: &Game, n: &str) -> usize {
    g.battlefield
        .iter()
        .filter(|&&c| {
            g.obj(c).controller == A
                && g.obj(c).token
                && (g.characteristics(c).types.has_subtype(n) || g.obj(c).card.name == n)
        })
        .count()
}
fn life(g: &Game) -> (i32, i32) {
    (g.player(A).life, g.player(B).life)
}
fn hand(g: &Game, p: PlayerId) -> usize {
    g.player(p).hand.len()
}
fn grave(g: &Game, p: PlayerId, n: &str) -> usize {
    count(g, &g.player(p).graveyard, n)
}
pub(super) fn prepare(_: &mut Game, _: &Value) {}
pub(super) fn pick(_: &Game, _: &Value, _: &practice::Menu, _: &Selection) -> Option<usize> {
    None
}
pub(super) fn resolved(g: &Game, row: &Value) {
    let src = source(g, row);
    assert_eq!(g.obj(src).controller, A);
    if matches!(
        index(row),
        7390 | 7400 | 7412 | 7422 | 7450 | 7453 | 7472 | 7483 | 7484 | 7485
    ) {
        assert!(g.obj(src).attached_to.is_some());
    }
}
pub(super) fn activate(_: Game, row: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    super::super::stride_tests::trigger::branch(row, frames, replies);
}
pub(super) fn check(mut g: Game, row: &Value) {
    prepare(&mut g, row);
    let n = row["name"].as_str().unwrap();
    let mut r = Run::new(index(row));
    if r.i == 7470 {
        check_commander_pool(row["key"].as_str().unwrap());
    }
    let card = g.player(A).hand[0];
    let a = practice::bot(&g, A);
    assert!(
        matches!(a,Action::Cast{card:id,..}if id==card),
        "expected cast got {a:?}"
    );
    submit(&mut g, a);
    r.settle(&mut g);
    resolved(&g, row);
    let src = source(&g, row);
    assert_ne!(src, card);

    if !row["support"].as_array().unwrap().is_empty()
        || matches!(
            r.i,
            7390 | 7400
                | 7412
                | 7422
                | 7434
                | 7439
                | 7447
                | 7498
                | 7441
                | 7444
                | 7456
                | 7450
                | 7453
                | 7472
                | 7475
                | 7483
                | 7484
                | 7485
        )
    {
        let mut f = row["fixture"].clone();
        f["players"][0]["hand"]
            .as_array_mut()
            .unwrap()
            .extend(row["support"].as_array().unwrap().clone());
        if r.i == 7444 {
            f["players"][0]["battlefield"]
                .as_array_mut()
                .unwrap()
                .push(json!("Teferi, Hero of Dominaria"));
        }
        if r.i == 7456 || r.i == 7396 {
            f["players"][0]["battlefield"]
                .as_array_mut()
                .unwrap()
                .push(json!(BS));
        }
        if r.i == 7441 {
            f["players"][0]["battlefield"]
                .as_array_mut()
                .unwrap()
                .push(json!("Test Spacecraft"));
        }
        if r.i == 7475 {
            f["players"][1]["battlefield"]
                .as_array_mut()
                .unwrap()
                .push(json!("Test Eidolon"));
        }
        let mut db=practice::catalog_db(&[
 "Name:Test Spacecraft\nManaCost:2\nTypes:Artifact Spacecraft",
 "Name:Test Eidolon\nManaCost:2\nTypes:Enchantment Creature Spirit\nPT:1/1",
 "Name:Test Adventure\nManaCost:G\nTypes:Creature Human\nPT:1/1\nAlternateMode:Adventure\nALTERNATE\nName:Test Story\nManaCost:G\nTypes:Instant Adventure\nA:SP$ Draw | NumCards$ 1 | SpellDescription$ Draw a card."
 ]);
        g = scenario::build(&mut db, &serde_json::from_value(f).unwrap()).unwrap();
        if matches!(r.i, 7386 | 7426 | 7458 | 7470) {
            g.set_card_library(std::sync::Arc::new(mtg_engine::db::CardLibrary::new(db)));
        }
        let target = match r.i {
            7390 | 7412 | 7422 | 7450 | 7453 | 7472 | 7483 => Some(Target::Object(find(&g, BE))),
            7484 => Some(Target::Object(find(&g, OP))),
            7400 | 7485 => Some(Target::Object(find(&g, "Forest"))),
            _ => None,
        };
        r.cast(&mut g, A, n, target);
    }
    let src = source(&g, row);
    effect(&mut g, &mut r, src, n);
}
fn source(g: &Game, row: &Value) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| {
            g.obj(id).card.name == row["name"] && g.obj(id).moved_from.is_some() && !g.obj(id).token
        })
        .expect("cast permanent")
}
fn block(g: &mut Game, r: &mut Run, attacker: ObjectId, blockers: &[ObjectId]) {
    r.until(g, |g| {
        matches!(g.pending(), Decision::DeclareBlockers { .. })
    });
    submit(
        g,
        Action::DeclareBlockers {
            blocks: blockers.iter().map(|&b| (b, attacker)).collect(),
        },
    );
    r.settle(g);
}
fn tapped(g: &mut Game, x: ObjectId) {
    std::sync::Arc::make_mut(&mut g.objects[x.0 as usize]).tapped = true;
    g.refresh();
}
fn add(g: &mut Game, x: ObjectId, k: CounterKind) {
    std::sync::Arc::make_mut(&mut g.objects[x.0 as usize])
        .counters
        .insert(k, 1);
    g.refresh();
}
fn use_ability(g: &mut Game, r: &mut Run, id: ObjectId, on: ObjectId) {
    let a=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets.is_empty()||choices.targets.iter().flatten().any(|&t|t==Target::Object(on)))).expect("legal activation");
    submit(g, a);
    r.settle(g);
}
fn effect(g: &mut Game, r: &mut Run, src: ObjectId, n: &str) {
    use Keyword::*;
    let i = r.i;
    let bear = find(g, BE);
    let crow = find(g, CW);
    let enemy = find(g, OP);
    let hit = |x| Some(Target::Object(x));
    let you = Target::Player(B);
    let host = |g: &Game| g.obj(src).attached_to.unwrap();
    let kill = |g: &mut Game, r: &mut Run, x| r.cast(g, A, M, hit(x));
    let atk = |g: &mut Game, r: &mut Run| {
        r.next(g);
        r.attack(g, A, &[src], you);
    };
    let through = |g: &mut Game, r: &mut Run| {
        atk(g, r);
        r.phase(g, A, Step::Main2);
    };
    let base = g.card_view(src).power.unwrap_or(0);
    match i {
        7384 => {
            add(g, enemy, CounterKind::M1M1);
            r.next(g);
            assert_eq!(grave(g, B, OP), 1);
            assert!(g.battlefield.contains(&bear));
        }
        7385 => {
            r.next(g);
            assert_eq!(grave(g, B, ME) + grave(g, B, BS), 1);
            assert!(g.battlefield.contains(&src));
        }
        7386 | 7451 => {
            let pool: Vec<_> = practice::printing(n)
                .script
                .split_once("Spellbook$ ")
                .unwrap()
                .1
                .lines()
                .next()
                .unwrap()
                .split(',')
                .map(|v| v.replace(';', ","))
                .collect();
            assert_eq!(pool.len(), 15);
            for option in &pool {
                let def = g
                    .outside_card_def(src, option)
                    .unwrap_or_else(|| panic!("missing {option}"));
                assert_eq!(&def.name, option);
                assert_eq!(practice::printing(option).name, option);
            }
            let before = hand(g, A);
            let mut chosen = std::collections::HashSet::new();
            // A deterministic shuffle lets us choose each distinct offered option.
            for mode in 0..3 {
                r.mode = mode;
                let mut branch = g.clone();
                if i == 7386 {
                    kill(&mut branch, r, src)
                } else {
                    atk(&mut branch, r)
                }
                assert_eq!(hand(&branch, A), before + if i == 7451 { 2 } else { 0 });
                let picked = &branch.obj(*branch.player(A).hand.last().unwrap()).card.name;
                assert!(pool.contains(picked), "{picked}");
                assert!(chosen.insert(picked.clone()), "{picked}");
            }
        }
        7387 | 7463 => {
            let mut h = g.clone();
            r.next(g);
            assert!(g.battlefield.contains(&src));
            r.accept = false;
            r.next(&mut h);
            assert_eq!(grave(&h, A, n), 1);
            if i == 7463 {
                r.accept = true;
                kill(g, r, src);
                assert_eq!(count(g, &g.player(A).hand, "Ghost Warden"), 1);
            }
        }
        7388 => {
            r.next(g);
            assert_eq!(life(g).0, 39);
            assert!(kw(g, find(g, BA), Haste));
            r.phase(g, B, Step::Main1);
            assert_eq!(count(g, &g.player(A).exile, BA), 1);
        }
        7389 => {
            kill(g, r, src);
            assert_eq!(count(g, &g.player(A).hand, "Plains"), 1);
            assert_eq!(g.player(A).library.len(), 16);
        }
        7390 | 7472 => {
            r.attack(g, A, &[bear], you);
            r.phase(g, A, Step::Main2);
            if i == 7390 {
                assert_eq!(g.player(B).graveyard.len(), 2)
            } else {
                assert_eq!(grave(g, B, ME) + grave(g, B, BS), 1)
            }
        }
        7391 | 7465 | 7473 => {
            r.next(g);
            let other = find(g, CH);
            r.attack(g, A, &[src, other, bear], you);
            assert_eq!(stat(g, src).0, base + if i == 7473 { 2 } else { 1 });
            r.phase(g, B, Step::Main1);
            assert_eq!(stat(g, src).0, base);
        }
        7392 | 7393 => {
            r.next(g);
            r.cast(g, A, BS, None);
            assert_eq!(life(g).0, 40);
            assert!(!kw(g, src, Flying));
            r.cast(g, A, BS, None);
            if i == 7392 {
                r.cast(g, A, BS, None);
                assert_eq!(life(g).0, 42)
            } else {
                assert_eq!(stat(g, src), (4, 4));
                assert!(kw(g, src, Flying));
                r.attack(g, A, &[src], you);
                assert_eq!(count(g, &g.player(A).hand, n), 1);
                r.phase(g, B, Step::Main1);
                assert_eq!(stat(g, src), (2, 2));
            }
        }
        7394 => {
            r.target = Some(you);
            r.phase(g, B, Step::Main1);
            r.cast(g, A, SH, Some(you));
            assert_eq!(life(g).1, 37);
            r.cast(g, A, SH, Some(you));
            assert_eq!(life(g).1, 35);
        }
        7395 | 7427 | 7440 | 7464 => {
            r.target = Some(you);
            r.next(g);
            let attacker = if i == 7440 { bear } else { src };
            r.attack(g, A, &[attacker], you);
            let old = hand(g, A);
            block(g, r, attacker, &[enemy]);
            match i {
                7395 => assert_eq!(hand(g, A), old + 2),
                7427 => assert_eq!((grave(g, A, n), grave(g, B, OP)), (1, 1)),
                _ => assert_eq!(life(g).1, 39),
            }
        }
        7396 => {
            let x = find(g, BS);
            tapped(g, x);
            r.target = hit(x);
            kill(g, r, src);
            assert!(!g.obj(x).tapped);
        }
        7397 => {
            tapped(g, src);
            r.next(g);
            assert!(g.obj(src).tapped);
            r.cast(g, A, BS, None);
            assert!(!g.obj(src).tapped);
        }
        7398 => {
            let k = hand(g, A);
            r.cast(g, A, SP, None);
            assert_eq!(hand(g, A), k + 1);
            kill(g, r, src);
            assert_eq!(count(g, &g.player(A).hand, "Ghost Warden"), 1);
        }
        7399 => {
            r.next(g);
            r.attack(g, A, &[src, bear], you);
            block(g, r, bear, &[enemy]);
            r.phase(g, A, Step::Main2);
            assert_eq!(life(g).1, 37);
            assert_eq!(grave(g, B, OP), 1);
        }
        7400 | 7485 => {
            r.next(g);
            r.mana(g, host(g));
            assert_eq!(g.player(A).pool.total(), if i == 7400 { 2 } else { 3 });
        }
        7401 => {
            r.cast(g, A, "Hill Giant", None);
            assert_eq!(plus(g, src), 1);
        }
        7402 => {
            tapped(g, bear);
            tapped(g, enemy);
            r.next(g);
            assert_eq!(life(g).0, 38);
            assert!(g.obj(bear).tapped && g.obj(enemy).tapped);
        }
        7403 | 7431 => {
            let (first, second, k) = if i == 7403 {
                (OP, "Raging Goblin", FirstStrike)
            } else {
                (WI, OP, Fear)
            };
            r.cast(g, A, first, None);
            assert_eq!(stat(g, src).0, base + 1);
            assert!(!kw(g, src, k.clone()));
            r.cast(g, A, second, None);
            assert!(kw(g, src, k.clone()));
            r.phase(g, B, Step::Main1);
            assert!(!kw(g, src, k));
            assert_eq!(stat(g, src).0, base);
        }
        7404 => {
            for j in 0..2 {
                let mut h = g.clone();
                r.mode = j;
                atk(&mut h, r);
                assert_eq!(
                    (tokens(&h, "Treasure"), plus(&h, bear)),
                    if j == 0 { (4, 0) } else { (0, 2) }
                );
            }
        }
        7405 => {
            let k = hand(g, A);
            r.cast(g, A, "Eldrazi Devastator", None);
            assert_eq!(hand(g, A), k + 1);
        }
        7406 => {
            let mut h = g.clone();
            r.next(g);
            assert_eq!(plus(g, src), 1);
            assert_eq!(count(g, &g.player(A).exile, WI), 1);
            r.accept = false;
            r.next(&mut h);
            assert!(h.obj(src).tapped);
        }
        7407 => {
            for j in 0..3 {
                let mut h = g.clone();
                r.mode = j;
                r.next(&mut h);
                match j {
                    0 => assert_eq!(life(&h), (42, 40)),
                    1 => assert_eq!(h.player(A).graveyard.len(), 1),
                    _ => assert_eq!(life(&h), (40, 39)),
                }
            }
        }
        7408 => {
            r.next(g);
            assert_eq!(count(g, &g.player(A).hand, DV), 1);
            r.cast(g, A, SH, Some(you));
            assert_eq!(life(g).1, 37);
        }
        7409 => {
            r.cast(g, B, "Unsummon", hit(enemy));
            assert_eq!(stat(g, tok(g, "Elemental")), (4, 4));
        }
        7410 | 7411 => {
            r.target = hit(bear);
            r.next(g);
            r.attack(g, A, &[src, bear], you);
            assert_eq!(stat(g, bear), (3, 3));
            assert_eq!(stat(g, src).0, base + 1);
            r.phase(g, B, Step::Main1);
            assert_eq!(plus(g, bear), if i == 7410 { 0 } else { 1 });
        }
        7412 => {
            r.phase(g, B, Step::Main1);
            r.attack(g, B, &[enemy], Target::Player(A));
            block(g, r, enemy, &[bear]);
            assert_eq!(life(g).0, 43);
        }
        7413 | 7442 | 7494 => {
            if i != 7494 {
                kill(g, r, src)
            } else {
                r.attack(g, A, &[bear], you)
            }
            let army = tok(g, "Army");
            assert_eq!(plus(g, army), if i == 7413 { 4 } else { 2 });
            assert!(g.characteristics(army).types.has_subtype(if i == 7442 {
                "Zombie"
            } else {
                "Goblin"
            }));
        }
        7414 | 7418 | 7428 | 7429 | 7495 => {
            r.next(g);
            let pilot = find(g, BA);
            if i == 7414 {
                assert_eq!(stat(g, find(g, CH)).0, 2)
            }
            if i == 7495 {
                assert!(kw(g, src, Haste));
            }
            use_ability(g, r, src, pilot);
            assert!(g.obj(pilot).tapped || g.obj(bear).tapped);
            assert!(g.card_view(src).power.is_some());
            if i == 7418 {
                assert!(kw(g, src, Reach));
                r.cast(g, A, "Disenchant", hit(src));
                assert_eq!(tokens(g, "Clue"), 1);
            } else {
                let k = hand(g, B);
                r.target = hit(crow);
                r.attack(g, A, &[src, crow], you);
                match i {
                    7414 => {
                        r.phase(g, A, Step::Main2);
                        assert_eq!(hand(g, B), k - 1);
                    }
                    7428 => {
                        assert!(!g.player(A).exile.is_empty());
                        r.phase(g, B, Step::Main1);
                        assert!(g.player(A).exile.is_empty());
                        assert!(g.obj(find(g, BA)).tapped || g.obj(find(g, BE)).tapped);
                    }
                    7429 => assert_eq!(plus(g, crow), 2),
                    _ => assert!(g
                        .battlefield
                        .iter()
                        .any(|&o| g.obj(o).tapped && g.obj(o).card.name == "Forest")),
                }
            }
        }
        7415 => {
            let k = hand(g, A);
            r.cast(g, A, "Disenchant", hit(find(g, "Glorious Anthem")));
            assert_eq!(hand(g, A), k);
        }
        7416 => {
            add(g, bear, CounterKind::P1P1);
            r.target = hit(bear);
            through(g, r);
            assert_eq!(plus(g, bear), 0);
        }
        7417 => {
            kill(g, r, enemy);
            assert_eq!((plus(g, bear), plus(g, crow), plus(g, src)), (1, 1, 1));
        }
        7419 => {
            r.phase(g, B, Step::Main1);
            assert_eq!(grave(g, A, "Jace, Memory Adept"), 1);
        }
        7420 => {
            assert!(g
                .card_view(src)
                .keywords
                .iter()
                .any(|k| matches!(k, Ward(_))));
            r.cast(g, A, BA, None);
            assert_eq!(plus(g, src), 1);
            r.phase(g, B, Step::Main1);
            assert_eq!(stat(g, tok(g, "Fractal")), (3, 3));
        }
        7421 => {
            let k = hand(g, A);
            r.cast(g, A, PN, hit(src));
            assert_eq!(hand(g, A), k);
        }
        7422 => {
            assert_eq!(stat(g, bear), (4, 2));
            kill(g, r, bear);
            let id = find(g, BE);
            assert_ne!(id, bear);
            assert!(g.obj(id).tapped);
        }
        7423 => {
            r.cast(g, A, "Test Adventure", None);
            assert_eq!(stat(g, src).0, base + 1);
            r.phase(g, B, Step::Main1);
            assert_eq!(stat(g, src).0, base);
        }
        7424 => {
            kill(g, r, src);
            assert_eq!(count(g, &g.player(A).hand, DC), 1);
        }
        7425 => {
            r.phase(g, B, Step::Main1);
            r.attack(g, B, &[enemy], Target::Player(A));
            assert_eq!(plus(g, src), 1);
        }
        7426 => {
            r.cast(g, A, GG, hit(bear));
            assert_eq!(count(g, &g.player(A).hand, n), 1);
            r.attack(g, A, &[crow], you);
            assert_eq!(stat(g, crow), (2, 3));
        }
        7430 => {
            for x in [enemy, find(g, ME)] {
                r.cast(g, A, PN, hit(x));
            }
            assert_eq!(g.player(A).library.len(), 16);
            assert!(g.cant_block(src));
        }
        7432 => {
            atk(g, r);
            assert_eq!(count(g, &g.player(B).exile, "Forest"), 1);
        }
        7433 => {
            for mode in 0..2 {
                let mut h = g.clone();
                r.mode = mode;
                r.target = hit(bear);
                r.cast(&mut h, A, DV, None);
                if mode == 0 {
                    assert!(kw(&h, bear, Flying))
                } else {
                    assert!(h.obj(bear).tapped)
                }
            }
        }
        7434 => {
            r.next(g);
            assert_eq!(life(g).0, 38);
        }
        7435 => {
            r.next(g);
            assert_eq!(g.player(B).exile.len(), 6);
            assert!(g.player(B).graveyard.is_empty());
        }
        7436 => {
            atk(g, r);
            assert_eq!(hand(g, A), 2);
        }
        7437 => {
            r.phase(g, B, Step::Main1);
            r.cast(g, B, "Elite Vanguard", None);
            assert_eq!(life(g).1, 38);
        }
        7438 | 7461 => {
            r.target = hit(bear);
            if i == 7461 {
                r.next(g);
                assert_eq!(stat(g, bear), (4, 4));
            } else {
                r.until(g, |h| {
                    matches!(h.pending(), Decision::DeclareAttackers { .. })
                });
                assert!(kw(g, bear, Haste));
                assert_eq!(stat(g, bear), (4, 2));
            }
            r.phase(g, B, Step::Main1);
            assert_eq!(grave(g, A, BE), 1);
        }
        7439 | 7447 => {
            through(g, r);
            if i == 7439 {
                assert_eq!(hand(g, B), 2)
            } else {
                assert_eq!(hand(g, A), 2);
            }
        }
        7441 => {
            let ship = find(g, "Test Spacecraft");
            assert!(kw(g, ship, Hexproof));
            let k = hand(g, A);
            atk(g, r);
            assert_eq!(hand(g, A), k + 1);
            assert_eq!(g.player(A).graveyard.len(), 1);
            r.phase(g, B, Step::Main1);
            assert!(!kw(g, ship, Hexproof));
        }
        7443 | 7480 => {
            let p = if i == 7443 { A } else { B };
            if p == B {
                r.phase(g, B, Step::Main1)
            }
            r.cast(g, p, ME, None);
            assert_eq!((grave(g, p, ME), grave(g, A, n)), (1, 1));
        }
        7444 => {
            atk(g, r);
            assert_eq!(hand(g, A), 2);
        }
        7445 => {
            let mut h = g.clone();
            r.next(&mut h);
            assert_eq!(grave(&h, A, n), 1);
            add(g, bear, CounterKind::P1P1);
            r.next(g);
            assert_eq!(plus(g, bear), 0);
            assert!(g.battlefield.contains(&src));
        }
        7446 => {
            kill(g, r, src);
            assert_eq!(g.player(A).graveyard.len(), 3);
            assert_eq!(g.player(B).graveyard.len(), 2);
        }
        7448 => {
            r.next(g);
            r.attack(g, A, &[src, bear], you);
            assert!(kw(g, bear, FirstStrike));
            r.phase(g, B, Step::Main1);
            assert!(!kw(g, bear, FirstStrike));
        }
        7449 | 7492 => {
            let mut h = g.clone();
            r.phase(&mut h, B, Step::Main1);
            assert_eq!(plus(&h, src), 0);
            if i == 7492 {
                r.cast(g, A, "Unsummon", hit(bear));
            } else {
                kill(g, r, enemy)
            }
            r.phase(g, B, Step::Main1);
            assert_eq!(plus(g, src), 1);
        }
        7450 => {
            assert_eq!(stat(g, bear), (6, 6));
            r.cast(g, A, GG, hit(bear));
            assert_eq!(stat(g, bear), (5, 5));
            assert_eq!(grave(g, A, n), 1);
        }
        7452 => {
            r.cast(g, B, "Lightning Bolt", hit(src));
            assert_eq!(tokens(g, "Clue"), 1);
        }
        7453 => {
            r.attack(g, A, &[bear], you);
            assert_eq!(life(g).0, 38);
        }
        7454 => {
            r.phase(g, B, Step::Main1);
            r.cast(g, B, SP, None);
            assert_eq!(life(g).1, 38);
        }
        7455 => {
            add(g, enemy, CounterKind::M1M1);
            r.next(g);
            r.until(g, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            assert!(g
                .clone()
                .submit(A, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
            submit(
                g,
                Action::DeclareAttackers {
                    attackers: vec![(src, you)],
                },
            );
            block(g, r, src, &[enemy]);
            r.phase(g, A, Step::Main2);
            assert_eq!(g.obj(src).damage, 0);
            assert_eq!(grave(g, B, OP), 1);
            assert_eq!(plus(g, src), 2);
        }
        7456 => {
            use_ability(g, r, find(g, BS), bear);
            r.attack(g, A, &[bear], you);
            assert!(kw(g, bear, Menace));
            r.phase(g, B, Step::Main1);
            assert!(!kw(g, bear, Menace));
        }
        7457 => {
            r.next(g);
            assert_eq!(life(g).0, 44);
        }
        7458 => {
            let mut results = Vec::new();
            for mode in 0..2 {
                r.mode = mode;
                let mut branch = g.clone();
                kill(&mut branch, r, src);
                assert_eq!(hand(&branch, A), hand(g, A));
                results.push(
                    branch
                        .obj(*branch.player(A).hand.last().unwrap())
                        .card
                        .name
                        .clone(),
                );
            }
            results.sort();
            assert_eq!(results, ["Electrolyze", "Ionize"]);
        }
        7459 => {
            r.cast(g, A, SP, None);
            assert_eq!(stat(g, src), (4, 4));
            assert!(g.characteristics(src).types.has_subtype("Spirit"));
            r.phase(g, B, Step::Main1);
            assert!(g.card_view(src).power.is_none());
        }
        7460 => {
            r.next(g);
            tapped(g, enemy);
            r.attack(g, A, &[src], you);
            assert!(!g.obj(enemy).tapped);
        }
        7462 => {
            let k = g.card_view(src).keywords.len();
            r.cast(g, A, SP, None);
            assert_eq!(g.card_view(src).keywords.len(), k + 1);
            r.phase(g, B, Step::Main1);
            assert_eq!(g.card_view(src).keywords.len(), k);
        }
        7466 => {
            tapped(g, src);
            r.next(g);
            assert_eq!(stat(g, src).0, base + 2);
            r.phase(g, B, Step::Main1);
            assert_eq!(stat(g, src).0, base);
        }
        7467 => {
            for _ in 0..12 {
                r.next(g);
                if !g.battlefield.contains(&src) {
                    assert_eq!(life(g), (37, 37));
                    assert_eq!(grave(g, A, BE), 1);
                    return;
                }
                assert_eq!(life(g), (40, 40));
            }
            panic!("no 1 in 12 rolls");
        }
        7468 => {
            add(g, bear, CounterKind::Named("OIL".into()));
            atk(g, r);
            assert_eq!(stat(g, src).0, base + 1);
        }
        7469 => {
            r.cast(g, A, DC, None);
            assert_eq!(plus(g, src), 3);
        }
        7470 => {
            for j in 1..=2 {
                r.cast(g, A, BS, None);
                assert_eq!(stat(g, src).0, base + j);
                assert_eq!(count(g, &g.battlefield, "Monastery Mentor"), j as usize);
            }
            assert_eq!(tokens(g, "Monk"), 1);
        }
        7471 => {
            let mut h = g.clone();
            r.phase(&mut h, B, Step::Main1);
            assert_eq!(life(&h).1, 40);
            r.cast(g, A, BG, hit(bear));
            r.phase(g, B, Step::Main1);
            assert_eq!(life(g).1, 38);
        }
        7474 => {
            use_ability(g, r, src, bear);
            assert_eq!(g.obj(src).attached_to, Some(bear));
            r.cast(g, A, BS, None);
            assert_eq!(stat(g, bear), (4, 4));
            r.phase(g, B, Step::Main1);
            assert_eq!(stat(g, bear), (2, 2));
        }
        7475 => {
            r.cast(g, A, GG, hit(src));
            assert_eq!(grave(g, B, "Test Eidolon"), 1);
        }
        7476 => {
            r.phase(g, B, Step::Main1);
            let land = *g
                .battlefield
                .iter()
                .find(|&&c| g.obj(c).controller == B && g.obj(c).card.name == "Mountain")
                .unwrap();
            r.mana(g, land);
            assert_eq!(life(g).0, 41);
        }
        7477 => {
            let big = find(g, BA);
            r.attack(g, A, &[bear, big], you);
            assert_eq!(grave(g, A, BE), 1);
            assert_eq!(g.obj(big).damage, 2);
            assert_eq!(g.obj(crow).damage, 0);
        }
        7478 => {
            assert_eq!(stat(g, src).0, 2);
            let k = hand(g, A);
            kill(g, r, src);
            assert_eq!(hand(g, A), k);
        }
        7479 => {
            r.cast(g, A, CH, None);
            assert_eq!(tokens(g, "Food"), 1);
            r.cast(g, A, "Sacred Nectar", None);
            r.phase(g, B, Step::Main1);
            assert_eq!(plus(g, src), 1);
        }
        7481 => {
            r.next(g);
            let mut h = g.clone();
            r.attack(&mut h, A, &[src], you);
            r.phase(&mut h, B, Step::Main1);
            assert!(h.battlefield.contains(&src));
            r.phase(g, B, Step::Main1);
            assert_eq!(grave(g, A, n), 1);
        }
        7482 => {
            let mut h = g.clone();
            r.phase(&mut h, B, Step::Main1);
            assert_eq!(h.player(A).graveyard.len(), 0);
            r.attack(g, A, &[bear], you);
            r.phase(g, B, Step::Main1);
            assert_eq!(g.player(A).graveyard.len(), 1);
            assert_eq!(g.player(A).library.len(), 16);
        }
        7483 => {
            r.next(g);
            assert_eq!(count(g, &g.player(A).hand, n), 1);
            assert_eq!(count(g, &g.player(A).hand, BE), 1);
        }
        7484 => {
            assert_eq!(g.obj(enemy).controller, A);
            r.phase(g, B, Step::Main1);
            assert!(g.battlefield.contains(&src));
        }
        7486 => {
            r.cast(g, A, BS, None);
            assert_eq!(stat(g, src).0, base + 1);
            r.target = Some(you);
            atk(g, r);
            assert_eq!(g.player(B).graveyard.len(), 3);
        }
        7487 => {
            atk(g, r);
            assert_eq!(count(g, &g.player(A).hand, BS), 1);
        }
        7488 => {
            r.target = hit(bear);
            atk(g, r);
            assert_eq!(stat(g, bear), (3, 2));
            r.phase(g, B, Step::Main1);
            assert_eq!(stat(g, bear), (2, 2));
        }
        7489 => {
            r.cast(g, A, GG, hit(src));
            assert_eq!(count(g, &g.player(A).hand, PN), 1);
        }
        7490 => {
            let k = hand(g, A);
            kill(g, r, src);
            assert_eq!(hand(g, A), k);
        }
        7491 => {
            let x = find(g, "Merfolk Spy");
            tapped(g, x);
            tapped(g, bear);
            r.phase(g, B, Step::Main1);
            assert!(!g.obj(x).tapped && g.obj(bear).tapped);
        }
        7493 => {
            assert_eq!(stat(g, enemy), (1, 2));
            r.next(g);
            assert_eq!(g.player(A).graveyard.len(), 8);
        }
        7496 => {
            r.cast(g, A, BS, None);
            assert!(kw(g, bear, Haste));
            assert_eq!(stat(g, src).0, base + 2);
            r.phase(g, B, Step::Main1);
            assert!(!kw(g, bear, Haste));
        }
        7497 => {
            let k = g.battlefield.iter().filter(|&&c| g.obj(c).tapped).count();
            r.cast(g, A, DC, None);
            assert_eq!(
                g.battlefield.iter().filter(|&&c| g.obj(c).tapped).count(),
                k + 5
            );
            atk(g, r);
            assert_eq!(stat(g, src).0, base + 1);
        }
        7498 => {
            kill(g, r, src);
            assert_eq!(stat(g, tok(g, "Detective")), (2, 2));
        }
        7499 => {
            r.attack(g, A, &[bear], you);
            assert_eq!(plus(g, src), 1);
        }
        _ => panic!("unhandled trigger {i}"),
    }
}

// Lam is the only source that needs a library of conjurable cards in this
// commander game. All main decks are deliberately just basic Plains.
fn check_commander_pool(key: &str) {
    let entry = |key: &str, count: usize| {
        let (set, number) = key.split_once('/').unwrap();
        json!({"setCode":set, "collectorNumber":number, "count":count})
    };
    let land = include_str!(env!("MTGB_SA_PRINTINGS"))
        .lines()
        .filter_map(|l| l.strip_suffix("\tPlains"))
        .next()
        .unwrap();
    let players: Vec<practice::Deck> = (0..4)
        .map(|_| {
            serde_json::from_value(json!({
                "cards":[entry(land,99)],"commanders":[entry(key,1)]
            }))
            .unwrap()
        })
        .collect();
    let (g, printings) = practice::start(&players, 123, A, 40, false, "commander").unwrap();
    assert_eq!(g.seat.commanders.len(), 4);
    for &(_, commander) in &g.seat.commanders {
        assert_eq!(printings.key(&g, commander), key);
        assert_eq!(
            g.outside_card_def(commander, "Monastery Mentor")
                .unwrap()
                .name,
            "Monastery Mentor"
        );
    }
}
