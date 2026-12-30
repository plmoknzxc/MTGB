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
// The trigger lane occupies the contiguous, frozen sequence 8769 through 8858.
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
}
impl Run {
    fn new(i: u64) -> Self {
        Self {
            i,
            target: None,
            accept: true,
        }
    }
    fn step(&mut self, g: &mut Game) {
        let p = g.pending().player().unwrap();

        let a = match g.pending() {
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
                options.truncate(max);
                Action::PickCards { cards: options }
            }
            Decision::PickTargets { options, max, .. } => Action::PickTargets {
                targets: options.into_iter().take(max).collect(),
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

const WI: &str = "Fugitive Wizard";
const M: &str = "Murder";
const DV: &str = "Divination";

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
pub(super) fn prepare(g: &mut Game, row: &Value) {
    if index(row) == 8796 {
        let x = find(g, ME);
        std::sync::Arc::make_mut(&mut g.objects[x.0 as usize]).token = true;
        g.refresh()
    }
}
pub(super) fn pick(g: &Game, row: &Value, m: &practice::Menu, sel: &Selection) -> Option<usize> {
    if index(row) == 8789 {
        let x = find(g, OP);
        if let Some(k) = m
            .choices
            .iter()
            .position(|c| c.key == format!("card:{}", x.0 + 1))
        {
            return Some(k);
        }
    }
    if matches!(index(row), 8781 | 8784 | 8790) {
        if let Some(k) = m.choices.iter().position(
            |c| matches!(&c.answer,Answer::Submit(Action::Cast{choices,..})if choices.x==2),
        ) {
            return Some(k);
        }
    }
    if sel.hand_menu.is_some() {
        return m.choices.iter().position(|c|matches!(&c.answer,Answer::Submit(Action::Cast{choices,..})if !choices.face_down&&choices.alt.is_none()));
    }
    None
}
pub(super) fn resolved(g: &Game, row: &Value) {
    let src = source(g, row);
    assert_eq!(g.obj(src).controller, A);
    let mut r = Run::new(index(row));
    r.target = Some(Target::Player(B));
    effect(&mut g.clone(), &mut r, src, row["name"].as_str().unwrap())
}
pub(super) fn activate(_: Game, row: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    if index(row) == 8847 {
        specialize("Sarevok the Usurper");
    }
    super::super::stride_tests::trigger::branch(row, frames, replies);
}
pub(super) fn check(mut g: Game, row: &Value) {
    if row["fixture"]["players"][0]["hand"]
        .as_array()
        .unwrap()
        .len()
        > 1
    {
        let mut fx = row["fixture"].clone();
        fx["players"][0]["hand"] = json!([row["name"]]);
        g = scenario::build(
            &mut practice::catalog_db(&[]),
            &serde_json::from_value(fx).unwrap(),
        )
        .unwrap();
    }
    prepare(&mut g, row);
    let src = g.player(A).hand[0];
    let act = practice::bot(&g, A);
    assert!(
        matches!(act,Action::Cast{card,..} if card==src),
        "AI {act:?}"
    );
    submit(&mut g, act);
    for _ in 0..120 {
        if ready(&g) {
            return;
        }
        let who = g.pending().player().unwrap();
        let act = if matches!(g.pending(), Decision::Priority { .. }) && g.cast_window().is_none() {
            Action::Pass
        } else {
            practice::bot(&g, who)
        };
        submit(&mut g, act)
    }
    panic!("AI did not settle")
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
    let hit = |x| Some(Target::Object(x));
    let you = Target::Player(B);
    let kill = |g: &mut Game, r: &mut Run, x| r.cast(g, B, M, hit(x));
    let attack = |g: &mut Game, r: &mut Run| {
        r.next(g);
        r.attack(g, A, &[src], you)
    };
    let hands = |g: &Game, n| count(g, &g.player(A).hand, n);
    let token = |g: &Game, t, k, p, v| {
        assert_eq!(tokens(g, t), k);
        assert_eq!(stat(g, tok(g, t)), (p, v))
    };
    let drawn = |g: &Game| assert_eq!(hands(g, "Plains"), 1);
    let elf = "Llanowar Elves";
    match i {
        8769 | 8785 => {
            let x = find(g, if i == 8769 { BE } else { elf });
            r.attack(g, A, &[x], you);
            kill(g, r, x);
            if i == 8769 {
                assert_eq!(hands(g, BE), 1)
            } else {
                drawn(g)
            }
        }
        8770 | 8771 | 8772 | 8777 | 8782 | 8786 | 8791 | 8793 | 8796 | 8813 | 8825 | 8856 => {
            let target = match i {
                8770 | 8813 | 8825 => elf,
                8777 => "Dauthi Slayer",
                8793 => BE,
                8796 => ME,
                8856 => CW,
                _ => CH,
            };
            let x = find(g, target);
            if i == 8793 {
                add(g, x, CounterKind::P1P1)
            }
            kill(g, r, x);
            match i {
                8770 => assert_eq!(life(g), (42, 38)),
                8771 | 8772 => assert_eq!(life(g), (40, 39)),
                8791 => {
                    drawn(g);
                    assert_eq!(life(g), (40, 39))
                }
                8793 => drawn(g),
                8796 => assert_eq!(life(g), (41, 39)),
                8813 => token(g, "Elf", 1, 1, 1),
                8825 => assert_eq!(hands(g, elf), 1),
                _ => assert_eq!(plus(g, src), 1),
            }
        }
        8773 => {
            r.cast(g, A, "Disenchant", hit(src));
            assert_eq!(grave(g, A, n), 1);
            kill(g, r, find(g, BE));
            token(g, "Zombie", 1, 2, 2);
            r.cast(g, A, M, hit(find(g, OP)));
            assert_eq!(count(g, &g.player(A).exile, n), 1)
        }
        8774 | 8799 => {
            r.phase(g, B, Step::Main1);
            let x = find(g, if i == 8774 { BA } else { OP });
            r.attack(g, B, &[x], Target::Player(A));
            block(g, r, x, &[if i == 8774 { src } else { find(g, BE) }]);
            if i == 8774 {
                r.phase(g, B, Step::Main2);
                assert_eq!((grave(g, A, n), grave(g, B, BA)), (1, 1))
            } else {
                assert_eq!(g.player(A).life, 42)
            }
        }
        8775 => {
            assert_eq!(plus(g, src), 1);
            kill(g, r, src);
            r.cast(g, A, "Stone Rain", hit(find(g, "Plains")));
            assert_eq!(hands(g, n), 1)
        }
        8776 | 8787 | 8812 => {
            r.cast(g, A, M, hit(find(g, OP)));
            if i == 8812 {
                assert_eq!(g.player(A).life, 41)
            } else {
                drawn(g);
                assert_eq!(g.player(A).life, if i == 8787 { 39 } else { 40 })
            }
        }
        8778 => {
            let x = find(g, BE);
            r.cast(g, A, "Holy Strength", hit(x));
            r.target = hit(g.player(A).graveyard[0]);
            kill(g, r, x);
            assert_eq!(hands(g, elf), 1)
        }
        8779 => {
            let x = find(g, BE);
            assert_eq!(g.obj(src).attached_to, Some(x));
            assert_eq!(stat(g, x), (5, 5));
            r.next(g);
            assert_eq!(grave(g, A, BE), 1)
        }
        8780 | 8821 | 8822 | 8846 => {
            if i == 8780 {
                // Blocking is not the same event as becoming blocked.
                let mut defending = g.clone();
                r.phase(&mut defending, B, Step::Main1);
                let baloth = find(&defending, BA);
                r.attack(&mut defending, B, &[baloth], Target::Player(A));
                block(&mut defending, r, baloth, &[src]);
                r.phase(&mut defending, B, Step::Main2);
                assert_eq!((grave(&defending, A, n), defending.player(A).life), (1, 40));
            }
            attack(g, r);
            let x = find(g, if i == 8780 { BA } else { OP });
            let blockers = if matches!(i, 8821 | 8822) {
                vec![x, find(g, ME)]
            } else {
                vec![x]
            };
            block(g, r, src, &blockers);
            match i {
                8780 => {
                    r.phase(g, A, Step::Main2);
                    assert_eq!(grave(g, A, n), 1);
                    assert_eq!(g.player(A).life, 44)
                }
                8821 => assert_eq!(stat(g, src), (7, 8)),
                8822 => {
                    assert_eq!(stat(g, src), (6, 6));
                    r.phase(g, B, Step::Main1);
                    assert_eq!(stat(g, src), (4, 4));
                }
                _ => assert_eq!(hand(g, A), 4),
            }
        }
        8781 => {
            assert_eq!(plus(g, src), 2);
            find(g, BE);
            assert_eq!(g.player(A).library.len(), 19)
        }
        8783 => token(g, "Insect", 2, 1, 1),
        8784 => {
            assert_eq!(plus(g, src), 2);
            attack(g, r);
            token(g, "Rabbit", 3, 1, 1)
        }
        8788 => {
            let x = find(g, WI);
            add(g, x, CounterKind::P1P1);
            kill(g, r, x);
            drawn(g);
            assert_eq!(g.player(A).life, 42)
        }
        8789 => assert_eq!(g.obj(*g.player(B).library.last().unwrap()).card.name, OP),
        8790 => {
            assert_eq!(stat(g, src), (4, 1));
            r.phase(g, B, Step::Main1);
            assert_eq!(grave(g, A, n), 1)
        }
        8792 => {
            assert!(kw(g, find(g, BE), Wither));
            r.cast(g, A, "Disfigure", hit(find(g, elf)));
            drawn(g)
        }
        8794 => assert_eq!(grave(g, B, ME), 1),
        8795 => {
            kill(g, r, src);
            assert_eq!(g.player(A).life, 45)
        }
        8797 => {
            r.attack(g, A, &[find(g, BE)], you);
            r.phase(g, B, Step::Main1);
            assert_eq!(grave(g, B, "Plains"), 4)
        }
        8798 => {
            r.phase(g, B, Step::Main1);
            assert_eq!(g.player(A).life, 37)
        }
        8800 => {
            attack(g, r);
            assert_eq!((grave(g, A, BE), grave(g, B, OP)), (1, 1));
            assert!(g.battlefield.contains(&src))
        }
        8801 => {
            let x = find(g, "Nyxborn Rollicker");
            r.phase(g, A, Step::BeginCombat);
            assert_eq!(stat(g, x), (2, 2));
            assert!(kw(g, x, Trample))
        }
        8802 | 8829 => {
            let x = find(g, BE);
            use_ability(g, r, src, x);
            assert_eq!(g.obj(src).attached_to, Some(x));
            if i == 8802 {
                assert_eq!(stat(g, x), (3, 3));
                kill(g, r, x);
                assert_eq!(hand(g, A), 2)
            } else {
                assert!(kw(g, x, Trample));
                r.next(g);
                assert_eq!(plus(g, x), 1)
            }
        }
        8803 | 8814 | 8840 => {
            attack(g, r);
            r.phase(g, A, Step::Main2);
            match i {
                8803 => {
                    assert_eq!(hand(g, A), 2);
                    assert_eq!(g.player(A).life, 39)
                }
                8814 => assert_eq!(plus(g, find(g, BE)), 1),
                _ => assert_eq!(grave(g, B, BS), 1),
            }
        }
        8804 => {
            kill(g, r, src);
            token(g, "Skeleton", 1, 2, 1);
            kill(g, r, tok(g, "Skeleton"));
            assert_eq!(hands(g, n), 1)
        }
        8805 => {
            r.next(g);
            assert_eq!(grave(g, A, BE) + grave(g, A, n), 1)
        }
        8806 => {
            kill(g, r, src);
            drawn(g)
        }
        8807 => {
            r.attack(g, A, &[find(g, BE)], you);
            assert_eq!(g.player(A).life, 41)
        }
        8808 | 8830 => {
            attack(g, r);
            assert_eq!(stat(g, find(g, WI)), (2, 1));
            if i == 8830 {
                assert_eq!(stat(g, src), (3, 2))
            }
        }
        8809 => {
            attack(g, r);
            r.next(g);
            assert_eq!(plus(g, src), 1)
        }
        8810 => {
            r.cast(g, A, DV, None);
            assert_eq!(g.player(B).life, 38);
            kill(g, r, src);
            token(g, "Horror", 2, 2, 2)
        }
        8811 | 8823 | 8858 => {
            r.next(g);
            let x = find(g, if i == 8858 { BA } else { BE });
            r.attack(g, A, &[src, x], you);
            match i {
                8811 => {
                    assert!(kw(g, src, Indestructible));
                    assert_eq!(stat(g, x), (3, 2))
                }
                8823 => assert_eq!(stat(g, src), (4, 2)),
                _ => assert_eq!(stat(g, src), (7, 4)),
            }
        }
        8815 => {
            let before = g.battlefield.len();
            r.phase(g, B, Step::Main1);
            assert_eq!(hand(g, A), 0);
            assert_eq!(g.battlefield.len() + 1, before);
            assert_eq!(g.player(A).graveyard.len(), 2)
        }
        8816 => {
            attack(g, r);
            token(g, "Devil", 1, 1, 1);
            let x = tok(g, "Devil");
            assert!(g.obj(x).tapped);
            assert!(g.combat.as_ref().unwrap().attackers.contains(&(x, you)))
        }
        8817 | 8820 => {
            r.cast(g, A, CH, None);
            if i == 8817 {
                assert_eq!(plus(g, src), 1);
                attack(g, r);
                assert!(kw(g, src, FirstStrike))
            } else {
                assert_eq!(g.player(B).life, 39)
            }
        }
        8818 | 8842 => {
            r.target = hit(find(g, OP));
            r.cast(g, A, BS, None);
            if i == 8818 {
                assert!(g.obj(find(g, OP)).tapped)
            } else {
                token(g, "Thopter", 1, 1, 1);
                let x = tok(g, "Thopter");
                assert!(kw(g, x, Haste) && kw(g, x, Flying))
            }
        }
        8819 => {
            let x = find(g, BE);
            add(g, x, CounterKind::P1P1); // Divination started in hand. Only the spell it draws can trigger proliferate.
            assert_eq!(hands(g, ME), 0);
            r.cast(g, A, DV, None);
            assert_eq!((plus(g, x), hands(g, ME)), (1, 1));
            r.target = hit(x);
            r.cast(g, A, ME, None);
            assert_eq!(plus(g, x), 2)
        }
        8824 => {
            r.next(g);
            assert_eq!(grave(g, A, n), 1)
        }
        8826 => {
            r.cast(g, B, SH, Some(Target::Player(A)));
            drawn(g);
            assert_eq!(g.player(A).life, 38)
        }
        8827 => {
            attack(g, r);
            assert_eq!(g.player(A).graveyard.len(), 1);
            assert_eq!(g.player(A).library.len(), 18)
        }
        8828 => {
            r.cast(g, B, SH, hit(src));
            assert_eq!(g.player(B).life, 37);
            assert_eq!(g.obj(src).damage, 2)
        }
        8831 => {
            r.next(g);
            assert_eq!(life(g), (38, 40))
        }
        8832 => {
            kill(g, r, src);
            tok(g, "Treasure");
        }
        8833 => {
            attack(g, r);
            assert!(g.obj(find(g, BS)).tapped)
        }
        8834 => {
            r.cast(g, A, WI, None);
            assert_eq!(g.player(B).life, 39)
        }
        8835 => {
            r.next(g);
            r.cast(g, A, ME, None);
            assert_eq!(g.player(A).pool.total(), 2)
        }
        8836 => {
            kill(g, r, src);
            assert_eq!(hands(g, "Craw Wurm"), 1)
        }
        8837 => {
            r.cast(g, A, "Raise Dead", hit(g.player(A).graveyard[0]));
            assert_eq!(stat(g, src), (4, 4));
            assert!(kw(g, src, Menace) && kw(g, src, Lifelink))
        }
        8838 => assert_eq!((grave(g, B, ME), g.player(A).life), (1, 45)),
        8839 => {
            attack(g, r);
            r.phase(g, A, Step::Main2);
            assert_eq!(grave(g, A, n), 1)
        }
        8841 => {
            r.cast(g, A, elf, None);
            assert_eq!(stat(g, src), (3, 5));
            r.cast(g, A, "Savannah Lions", None);
            assert!(kw(g, src, Vigilance));
            r.phase(g, B, Step::Main1);
            assert_eq!(stat(g, src), (2, 4));
            assert!(!kw(g, src, Vigilance))
        }
        8843 | 8845 => {
            r.next(g);
            assert_eq!(g.player(A).pool.total(), 1)
        }
        8844 => {
            attack(g, r);
            assert_eq!(hands(g, ME), 1)
        }
        8847 => {
            let x = find(g, BE);
            r.target = hit(x);
            r.phase(g, A, Step::BeginCombat);
            assert_eq!(stat(g, x), (4, 2))
        }
        8848 => {
            let x = *g
                .battlefield
                .iter()
                .find(|&&x| g.obj(x).card.name == "Island" && !g.obj(x).tapped)
                .unwrap();
            r.mana(g, x);
            assert_eq!(g.player(A).life, 39)
        }
        8849 => {
            r.next(g);
            assert_eq!(g.player(B).life, 39)
        }
        8850 => {
            r.accept = false;
            r.next(g);
            assert_eq!(grave(g, A, n), 1)
        }
        8851 => {
            r.next(g);
            assert_eq!(g.player(A).life, 38)
        }
        8852 => {
            r.cast(g, A, M, hit(find(g, ME)));
            assert_eq!(g.player(A).life, 41)
        }
        8853 => {
            r.phase(g, A, Step::BeginCombat);
            assert!(kw(g, src, DoubleStrike))
        }
        8854 => {
            r.cast(g, A, DV, None);
            assert_eq!(g.player(B).life, 39);
            r.cast(g, A, DV, None);
            assert_eq!(g.player(B).life, 37)
        }
        8855 => {
            g.players[B.0 as usize]
                .counters
                .insert(CounterKind::Named("POISON".into()), 1);
            g.refresh();
            attack(g, r);
            assert_eq!(stat(g, src), (3, 3))
        }
        8857 => {
            kill(g, r, src);
            assert_eq!(g.player(B).life, 38)
        }
        _ => panic!("{n}"),
    }
}
pub(super) fn specialize(n: &str) {
    use Keyword::*;
    let dragon = n == "Skanos, Dragon Vassal";
    let mut db = practice::catalog_db(&[]);
    for (code, land) in ["W", "U", "B", "R", "G"]
        .into_iter()
        .zip(["Plains", "Island", "Swamp", "Mountain", "Forest"])
    {
        let mut lands = vec![if dragon { "Forest" } else { "Swamp" }; 10];
        lands.push(BE);
        let fixture = json!({"name":"specialize","players":[{"life":40,"hand":[n,land],"battlefield":lands,"library":["Plains","Plains","Plains",CW],"graveyard":[OP,SH]},{"life":40,"library":["Island","Island"]}],"start":{"active":0,"phase":"main1","turn":5}});
        let mut g = scenario::build(&mut db, &serde_json::from_value(fixture).unwrap()).unwrap();
        let mut r = Run::new(if dragon { 8866 } else { 8847 });
        let bear = find(&g, BE);
        r.target = Some(Target::Object(bear));
        r.cast(&mut g, A, n, None);
        let id = find(&g, n);
        use_ability(&mut g, &mut r, id, bear);
        let face = practice::specialized(&g.obj(id).card.name).unwrap();
        assert_eq!(face.base, n);
        assert_eq!(face.state, format!("Specialize{code}"));
        assert_eq!(grave(&g, A, land), 1);
        let power = if dragon {
            match code {
                "W" | "U" => 4,
                "B" | "R" => 5,
                _ => 6,
            }
        } else {
            4
        };
        assert_eq!(stat(&g, id), (power, power));
        let bonus = if dragon {
            r.next(&mut g);
            r.attack(&mut g, A, &[id, bear], Target::Player(B));
            if code == "G" {
                assert!(!g.obj(bear).tapped);
            } else {
                assert!(kw(
                    &g,
                    bear,
                    match code {
                        "W" => Lifelink,
                        "U" => Flying,
                        "B" => Menace,
                        _ => FirstStrike,
                    }
                ));
            }
            power
        } else {
            r.phase(&mut g, A, Step::BeginCombat);
            match code {
                "W" => {
                    assert!(kw(&g, bear, FirstStrike));
                    1
                }
                "U" => 2,
                "B" => {
                    assert_eq!(grave(&g, A, CW), 3);
                    4
                }
                "R" => {
                    assert!(kw(&g, bear, Menace));
                    1
                }
                _ => {
                    assert!(kw(&g, bear, Trample));
                    1
                }
            }
        };
        assert_eq!(stat(&g, bear), (2 + bonus, 2), "{n} {code}");
        r.phase(&mut g, B, Step::Main1);
        assert_eq!(stat(&g, bear), (2, 2));
    }
}
