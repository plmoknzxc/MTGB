//! Batch 198 trigger scenarios. Each card gets a separate bot cast.
//! Test the trigger by playing on from the resolved client cast, including
//! any additional setup spells omitted from the bot's opening hand.
use super::*;
use mtg_engine::{
    card::{CounterKind, Keyword},
    scenario, Step,
};
const BE: &str = "Runeclaw Bear";
const OP: &str = "Walking Corpse";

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
            target: Some(Target::Player(B)),
            accept: true,
        }
    }
    fn step(&mut self, g: &mut Game) {
        let p = g.pending().player().unwrap();

        let a = match g.pending() {
            Decision::Arrange { cards, .. }
                if matches!(self.i, 9736 | 9886 | 9974 | 10045 | 10067 | 10095 | 10158) =>
            {
                Action::Arrange {
                    piles: vec![vec![], cards],
                }
            }
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::TriggerMode,
                ..
            } => Action::PickOptions { picks: vec![0] },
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
const ME: &str = "Memnite";
const BS: &str = "Bone Saw";
const SH: &str = "Shock";
const CH: &str = "Avian Changeling";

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
pub(super) fn prepare(g: &mut Game, row: &Value) {
    let i = index(row);
    if matches!(i, 9894 | 10070 | 10110 | 10184) {
        let u = find(g, ME);
        std::sync::Arc::make_mut(&mut g.objects[u.0 as usize]).token = true;
        g.refresh()
    }
}
pub(super) fn activate(_: Game, row: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    super::super::stride_tests::trigger::branch(row, frames, replies);
}
pub(super) fn pick(g: &Game, row: &Value, m: &practice::Menu, sel: &Selection) -> Option<usize> {
    let i = index(row);
    if matches!(i, 9719 | 9861) {
        if let Some(p) = m.choices.iter().position(|c| {
            matches!(&c.answer,Answer::Submit(Action::Cast{choices,..})if choices.x==2)
                || c.label == "2"
                || c.label == "X = 2"
        }) {
            return Some(p);
        }
    }
    if matches!(i, 9744 | 10164 | 9784 | 10012) && sel.cards.is_empty() {
        if let Some(p) = m
            .choices
            .iter()
            .position(|c| matches!(&c.answer, Answer::Toggle(_)) || c.key == "yes")
        {
            return Some(p);
        }
    }
    if sel.hand_menu.is_some() {
        return m.choices.iter().position(|c|matches!(&c.answer,Answer::Submit(Action::Cast{choices,..})if !choices.face_down&&choices.alt.is_none()));
    }
    let pick = match i {
        9756 | 9774 | 9787 | 9795 | 9802 | 9803 | 9807 | 9830 | 9849 | 9864 | 9866 | 9972
        | 9984 | 10005 | 10019 | 10020 | 10056 | 10113 | 10115 | 10119 | 10178 => {
            row["enemy"].as_str()
        }
        9777 | 9791 | 9800 | 9809 | 9853 | 9881 => Some("Plains"),
        10124 => Some("Swamp"),
        9736 | 9749 | 9755 | 9775 | 9779 | 9790 | 9839 | 9841 | 9848 | 9852 | 9877 | 9947
        | 9951 | 9953 | 9954 | 10038 | 10042 | 10045 | 10082 | 10092 | 10099 | 10121 | 10128
        | 10135 | 10155 | 10171 => row["ally"].as_str(),
        _ => None,
    };
    if let Some(n) = pick {
        for &id in &g.battlefield {
            if g.obj(id).card.name == n
                && !sel.new_targets.contains(&Target::Object(id))
                && !sel.cards.contains(&id)
            {
                if let Some(p) = m
                    .choices
                    .iter()
                    .position(|c| c.key == format!("card:{}", id.0 + 1))
                {
                    return Some(p);
                }
            }
        }
    }
    None
}
fn controlled(g: &Game, p: PlayerId) -> usize {
    g.battlefield
        .iter()
        .filter(|&&c| g.obj(c).controller == p)
        .count()
}
fn flash(g: &mut Game, r: &mut Run) {
    let id = *g
        .player(A)
        .graveyard
        .iter()
        .find(|&&c| g.obj(c).card.name == "Think Twice")
        .unwrap();
    let a = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| matches!(a,Action::Cast{choices,..} if choices.flashback))
        .unwrap();
    submit(g, a);
    r.settle(g);
    assert_eq!(count(g, &g.player(A).exile, "Think Twice"), 1)
}
fn lead(g: &mut Game, r: &mut Run) {
    let mut db = practice::catalog_db(&[
        "Name:Test Commander\nManaCost:G\nTypes:Legendary Creature Pirate\nPT:1/1\n",
    ]);
    let id = g.add_commander(A, db.get("Test Commander").unwrap());
    submit(g, Action::cast(id, vec![]));
    r.settle(g);
    assert!(g.is_commander(find(g, "Test Commander")))
}
pub(super) fn resolved(game: &Game, row: &Value) {
    let i = index(row);
    let n = row["name"].as_str().unwrap();
    let mut state = game.clone();
    let g = &mut state;
    let r = &mut Run::new(i);
    let ally = row["ally"].as_str().unwrap();
    let enemy = row["enemy"].as_str().unwrap();
    let foe = Target::Player(B);
    let me = Target::Player(A);
    let obj = Target::Object;
    let hh = |g: &Game, n: &str| count(g, &g.player(A).hand, n);
    let body = |g: &Game, n: &str| count(g, &g.battlefield, n);
    let ex = |g: &Game, p, n: &str| count(g, &g.player(p).exile, n);
    let deck = |g: &Game| g.player(A).library.len();
    let ha = |g: &Game| hand(g, A);
    let hb = |g: &Game| hand(g, B);
    let my = |g: &Game| life(g).0;
    let opp = |g: &Game| life(g).1;
    let before = ha(g);
    let lib = deck(g);
    let hp = "Whitesun's Passage";
    let gg = "Giant Growth";
    let rot = "Mind Rot";
    // With no other Zombie to reveal, the 0/0 goes to the graveyard.
    if i == 9873 {
        assert_eq!(body(g, n), 0);
        assert_eq!(grave(g, A, n), 1);
        r.next(g);
        assert_eq!(hh(g, n), 1);
        return;
    }
    let x = source(g, row);

    let host = |g: &Game| g.obj(x).attached_to.unwrap();
    let atk = |g: &mut Game, r: &mut Run, t| r.attack(g, A, &[t], foe);
    let after = |g: &mut Game, r: &mut Run| r.phase(g, A, Step::Main2);
    let end = |g: &mut Game, r: &mut Run| r.phase(g, A, Step::End);
    let combat = |g: &mut Game, r: &mut Run| r.phase(g, A, Step::BeginCombat);
    let other = |g: &mut Game, r: &mut Run| r.phase(g, B, Step::Main1);
    let up = |g: &mut Game, r: &mut Run| {
        other(g, r);
        r.phase(g, A, Step::Upkeep)
    };
    let swing = |g: &mut Game, r: &mut Run| {
        r.next(g);
        atk(g, r, x)
    };
    let hit = |g: &mut Game, r: &mut Run| {
        swing(g, r);
        after(g, r)
    };
    let equip = |g: &mut Game, r: &mut Run| {
        let id = find(g, ally);
        use_ability(g, r, x, id);
        assert_eq!(host(g), id);
        id
    };
    let tool = |g: &mut Game, r: &mut Run| {
        let id = equip(g, r);
        atk(g, r, id);
        id
    };
    let strike = |g: &mut Game, r: &mut Run| {
        let id = tool(g, r);
        after(g, r);
        id
    };
    let kill = |g: &mut Game, r: &mut Run, id| r.cast(g, B, M, Some(obj(id)));
    let shoot = |g: &mut Game, r: &mut Run, id| r.cast(g, B, SH, Some(obj(id)));
    let counter = |g: &mut Game, id| add(g, id, CounterKind::P1P1);
    let away = |g: &mut Game, r: &mut Run| r.attack(g, B, &[find(g, enemy)], me);
    let defend = |g: &mut Game, r: &mut Run| {
        away(g, r);
        block(g, r, find(g, enemy), &[x])
    };
    let crew = |g: &mut Game, r: &mut Run| {
        r.next(g);
        use_ability(g, r, x, find(g, ally));
        assert!(g.is_creature(x));
        atk(g, r, x)
    };
    let recast = |g: &mut Game, r: &mut Run| {
        kill(g, r, x);
        assert_eq!(grave(g, A, n), 1)
    };
    let tap = |g: &mut Game, r: &mut Run| {
        r.next(g);
        r.mana(g, host(g))
    };
    let grant = |g: &mut Game, r: &mut Run, id| r.cast(g, A, gg, Some(obj(id)));
    let check_token = |g: &Game, t: &str, p, v| {
        assert_eq!(tokens(g, t), 1);
        assert_eq!(stat(g, tok(g, t)), (p, v))
    };
    let delver = |g: &Game| assert!(g.seat.dungeons.contains_key(&A));
    use Keyword::*;
    macro_rules! ally {
        () => {
            find(g, ally)
        };
    }
    macro_rules! enemy {
        () => {
            find(g, enemy)
        };
    }
    macro_rules! cast {
        ($card:expr) => {
            r.cast(g, A, $card, None)
        };
        ($card:expr,$target:expr) => {
            r.cast(g, A, $card, Some($target))
        };
    }
    macro_rules! token {
        ($t:expr,$p:expr,$q:expr) => {
            check_token(g, $t, $p, $q)
        };
    }
    macro_rules! attack {
        () => {
            swing(g, r)
        };
        ($t:expr) => {
            atk(g, r, $t)
        };
    }
    macro_rules! blocked {
        () => {{
            swing(g, r);
            block(g, r, x, &[enemy!()])
        }};
    }
    macro_rules! both {
        () => {{
            r.next(g);
            r.attack(g, A, &[x, ally!()], foe)
        }};
    }
    match i {
        9719 | 9814 => {
            if i == 9719 {
                assert_eq!(plus(g, x), 2);
                assert_eq!(before, 0)
            }
            hit(g, r);
            assert_eq!(grave(g, B, enemy), 1)
        }
        9720 | 9911 | 10014 | 10142 => {
            blocked!();
            assert_eq!(grave(g, B, enemy), 1)
        }
        9721 | 9941 | 10006 => {
            hit(g, r);
            assert_eq!(ha(g), before + 2)
        }
        9722 | 9799 => {
            tool(g, r);
            assert_eq!(hh(g, if i == 9722 { ME } else { BE }), 1)
        }
        9723 => {
            defend(g, r);
            r.phase(g, B, Step::Main2);
            assert_eq!(count(g, &g.player(B).hand, enemy), 1)
        }
        9724 => {
            defend(g, r);
            assert_eq!(hh(g, n), 1);
            assert_eq!(body(g, ME), 1)
        }
        9725 => {
            defend(g, r);
            assert!(!kw(g, x, Defender) && g.characteristics(x).types.has_subtype("Giant"))
        }
        9726 => {
            assert_eq!(g.obj(x).controller, B);
            other(g, r);
            token!("Soldier", 1, 1)
        }
        9727 => {
            attack!();
            assert_eq!(plus(g, x), 1);
            end(g, r);
            assert_eq!(body(g, ME), 1)
        }
        9728 => {
            attack!();
            assert!(g.obj(find(g, ME)).tapped);
            after(g, r);
            assert_eq!(opp(g), 36)
        }
        9729 => {
            assert_eq!(before, 1);
            assert_eq!(stat(g, enemy!()).0, 1);
            attack!();
            assert_eq!(ha(g), 3)
        }
        9730 => {
            both!();
            assert_eq!(stat(g, x).0, 3)
        }
        9731 => {
            hit(g, r);
            assert!((1..=20).contains(&tokens(g, "Faerie")));
            assert!(kw(g, tok(g, "Faerie"), Flying))
        }
        9732 => {
            other(g, r);
            assert_eq!(opp(g), 39)
        }
        9733 => {
            combat(g, r);
            assert!(kw(g, ally!(), FirstStrike))
        }
        9734 => {
            attack!(ally!());
            assert_eq!(plus(g, x), 1);
            token!("Gnome", 1, 1);
            assert!(g.obj(tok(g, "Gnome")).tapped)
        }
        9735 => {
            cast!(ME);
            assert_eq!(plus(g, x), 1)
        }
        9736 | 10045 => {
            attack!(host(g));
            assert_eq!(g.obj(*g.player(A).library.first().unwrap()).card.name, SH);
            assert_eq!(
                g.obj(*g.player(A).library.last().unwrap()).card.name,
                "Plains"
            )
        }
        9737 => {
            recast(g, r);
            for _ in 0..3 {
                cast!(SH, foe)
            }
            combat(g, r);
            assert_eq!(body(g, n), 1)
        }
        9738 | 9974 | 10152 | 10183 => {
            other(g, r);
            cast!(SH, foe);
            match i {
                9738 => assert_eq!(plus(g, x), 1),
                9974 => assert_eq!(opp(g), 37),
                10152 => assert_eq!(g.player(A).graveyard.len(), 2),
                _ => assert_eq!(ha(g), 1),
            }
        }
        9739 | 9766 => {
            let u = tool(g, r);
            assert_eq!(plus(g, u), if i == 9739 { 1 } else { 4 })
        }
        9740 | 9887 | 9915 | 10013 | 10085 => {
            flash(g, r);
            match i {
                9740 => assert_eq!(my(g), 37),
                9887 => assert_eq!(tokens(g, "Food"), 1),
                9915 => token!("Alien", 2, 2),
                10013 => assert_eq!(tokens(g, "Bird"), 2),
                _ => assert_eq!(ha(g), 2),
            }
        }
        9741 | 9922 => {
            attack!();
            assert_eq!(my(g), 41)
        }
        9742 => {
            both!();
            assert_eq!(stat(g, x).0, 5)
        }
        9743 => {
            recast(g, r);
            cast!("Bloodbraid Elf");
            assert_eq!(hh(g, n), 1)
        }
        9744 => {
            assert_eq!(body(g, "Captain America, Liberator"), 1)
        }
        9745 => {
            both!();
            assert!(kw(g, ally!(), DoubleStrike))
        }
        9746 | 10079 => {
            attack!();
            assert_eq!(life(g), (41, 39))
        }
        9747 => {
            let id = strike(g, r);
            assert_eq!(stat(g, id), (3, 3))
        }
        9748 => {
            assert_eq!(tokens(g, "Soldier"), 1);
            attack!();
            assert_eq!(ha(g), before + 1);
            assert_eq!(deck(g) + 2, lib);
            assert_eq!(stat(g, ally!()), (3, 3))
        }
        9749 | 9783 | 9891 | 10155 => {
            r.target = Some(obj(enemy!()));
            if matches!(i, 9749 | 10155) {
                attack!(host(g))
            } else {
                tool(g, r);
            }
            assert!(g.obj(enemy!()).tapped);
            if i == 9891 {
                assert_eq!(plus(g, ally!()), 1)
            }
        }
        9750 => {
            let id = tok(g, "Robot");
            r.target = Some(obj(id));
            combat(g, r);
            assert_eq!(stat(g, id), (4, 1));
            assert!(kw(g, id, FirstStrike) && kw(g, id, Vigilance))
        }
        9751 | 10044 => {
            strike(g, r);
            assert_eq!(tokens(g, "Treasure"), 1)
        }
        9752 => {
            let k = controlled(g, A);
            attack!();
            assert_eq!(controlled(g, A) + ha(g), k + before)
        }
        9753 => {
            counter(g, x);
            hit(g, r);
            assert_eq!((my(g), ha(g)), (39, before + 2))
        }
        9754 => {
            blocked!();
            after(g, r);
            assert_eq!(life(g), (37, 37))
        }
        9755 => {
            let id = host(g);
            attack!(id);
            block(g, r, id, &[enemy!()]);
            assert_eq!(stat(g, id).0, 6);
            assert!(kw(g, id, Trample));
            other(g, r);
            assert_eq!(ha(g), before + 1)
        }
        9756 => {
            away(g, r);
            assert_eq!(ha(g), before + 1)
        }
        9757 | 10043 => {
            hit(g, r);
            assert_eq!(tokens(g, "Treasure"), 1)
        }
        9758 | 9771 | 9857 | 9986 | 10081 | 10186 => {
            r.target = Some(obj(x));
            grant(g, r, x);
            match i {
                9758 => assert_eq!(stat(g, x), (8, 10)),
                9857 => assert_eq!(stat(g, x).0, 5),
                9986 => assert!(g.obj(enemy!()).tapped),
                10186 => assert_eq!(deck(g) + 1, lib),
                _ => assert_eq!(plus(g, x), 1),
            }
        }
        9759 => {
            hit(g, r);
            assert_eq!(g.tickets_of(A), 2)
        }
        9760 | 9828 => {
            r.next(g);
            attack!(host(g));
            if i == 9760 {
                assert_eq!(deck(g) + 2, lib);
                assert_eq!(
                    g.battlefield
                        .iter()
                        .filter(|&&id| g.obj(id).controller == A && g.obj(id).card.name == "Plains")
                        .count(),
                    4
                )
            } else {
                assert_eq!(opp(g), 39)
            }
        }
        9761 | 9867 => {
            kill(g, r, ally!());
            r.next(g);
            assert_eq!(g.player(A).pool.total(), 1)
        }
        9762 => {
            attack!(x);
            after(g, r);
            assert_eq!(tokens(g, "Knight"), 2)
        }
        9763 => {
            other(g, r);
            assert_eq!(g.player(B).pool.total(), 1)
        }
        9764 => {
            strike(g, r);
            assert_eq!(tokens(g, n), 1)
        }
        9765 | 9938 | 10054 => {
            r.accept = false;
            up(g, r);
            assert_eq!(grave(g, A, n), 1)
        }
        9767 => {
            assert_eq!(tokens(g, "Junk"), 1);
            attack!();
            assert_eq!(tokens(g, "Junk"), 2);
            assert_eq!(my(g), 38)
        }
        9768 => {
            attack!();
            end(g, r);
            assert_eq!(grave(g, A, n), 1)
        }
        9769 | 9821 | 10114 | 10145 | 10148 => {
            let u = ally!();
            r.target = Some(obj(u));
            match i {
                9821 => cast!(BS),
                10114 | 10145 => end(g, r),
                10148 => attack!(),
                _ => hit(g, r),
            }
            assert_ne!(u, ally!());
            if i == 10114 {
                assert_eq!(plus(g, x), 1)
            }
        }
        9770 => {
            assert_eq!(body(g, n), 2);
            equip(g, r);
            use_ability(g, r, tok(g, n), ally!());
            assert!(kw(g, ally!(), DoubleStrike))
        }
        9772 => {
            other(g, r);
            r.target = Some(obj(enemy!()));
            cast!(CH);
            assert!(g.obj(enemy!()).tapped)
        }
        9773 => {
            end(g, r);
            token!("Thrull", 0, 1);
            r.accept = false;
            up(g, r);
            assert_eq!(grave(g, A, n), 1)
        }
        9774 => {
            assert_eq!(count(g, &g.player(B).hand, enemy), 1);
            r.target = Some(obj(ally!()));
            cast!("Craw Wurm");
            assert_eq!(hh(g, ally), 1)
        }
        9775 => {
            r.target = Some(obj(ally!()));
            attack!();
            assert!(kw(g, ally!(), DoubleStrike) && kw(g, ally!(), Lifelink))
        }
        9776 => {
            attack!();
            assert_eq!(tokens(g, "Treasure"), 1);
            assert_eq!(opp(g), 39)
        }
        9777 | 9853 | 9881 => {
            tap(g, r);
            assert_eq!(g.player(A).pool.total(), 2)
        }
        9778 => {
            attack!();
            assert_eq!(stat(g, x), (3, 3))
        }
        9779 => {
            let c = ally!();
            let k = plus(g, c);
            assert!(k > 0);
            attack!(c);
            assert_eq!(plus(g, c), 2 * k)
        }
        9780 | 10182 => {
            hit(g, r);
            assert_eq!(grave(g, B, enemy), 1)
        }
        9781 => {
            cast!(ME);
            assert_eq!(ha(g), 0);
            assert_eq!(grave(g, A, "Island"), 1)
        }
        9782 => {
            recast(g, r);
            let id = g.player(A).hand[0];
            let act = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..}if choices.alt.is_some()))
                .unwrap();
            submit(g, act);
            r.settle(g);
            assert_eq!(stat(g, find(g, n)), (3, 1))
        }
        9784 => {
            r.next(g);
            use_ability(g, r, find(g, BS), x);
            attack!(x);
            token!("Soldier", 1, 1)
        }
        9785 => {
            lead(g, r);
            attack!();
            assert_eq!(stat(g, x), (2, 2))
        }
        9786 => {
            hit(g, r);
            assert_eq!(hh(g, n), 1);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&id| g.obj(id).controller == A && g.obj(id).card.name == "Plains")
                    .count(),
                4
            )
        }
        9787 => {
            let t = find(g, "Getaway Car");
            use_ability(g, r, t, ally!());
            attack!(t);
            assert_eq!(ex(g, B, enemy), 1)
        }
        9788 | 9997 | 10174 => {
            r.accept = false;
            cast!(ME);
            assert_eq!(grave(g, A, ME), if i == 9788 { 2 } else { 1 })
        }
        9789 => {
            attack!();
            assert_eq!(stat(g, x), (4, 2))
        }
        9790 | 10171 => {
            let id = host(g);
            attack!(id);
            block(g, r, id, &[enemy!()]);
            after(g, r);
            if i == 9790 {
                assert_eq!(g.obj(enemy!()).controller, A)
            } else {
                assert_eq!(grave(g, B, enemy), 1)
            }
        }
        9791 => {
            tap(g, r);
            assert_eq!(grave(g, A, "Plains"), 3)
        }
        9792 => {
            r.target = Some(obj(enemy!()));
            attack!();
            assert_eq!(grave(g, B, enemy), 1);
            assert!(g
                .battlefield
                .iter()
                .any(|&c| g.obj(c).token && g.obj(c).tapped))
        }
        9793 => {
            both!();
            assert_eq!(plus(g, x), 1);
            assert_eq!(ha(g), before + 2)
        }
        9794 => {
            attack!();
            assert_eq!(stat(g, x).0, 10)
        }
        9795 => {
            away(g, r);
            assert_eq!((ha(g), my(g)), (before + 1, 39))
        }
        9796 => {
            assert_eq!(body(g, ME), 1);
            assert_eq!(lib, 22);
            attack!();
            assert_eq!(deck(g), 18)
        }
        9797 => {
            crew(g, r);
            after(g, r);
            assert_eq!(my(g), 43);
            assert_eq!(g.player(A).pool.total(), 3)
        }
        9798 => {
            kill(g, r, ally!());
            end(g, r);
            assert!(g.obj(tok(g, n)).tapped)
        }
        9800 => {
            tap(g, r);
            assert_eq!(my(g), 38)
        }
        9801 => {
            cast!(BS);
            combat(g, r);
            assert_eq!(tokens(g, n), 1)
        }
        9802 => {
            assert_eq!(g.player(B).exile.len(), 1);
            r.next(g);
            assert_eq!(g.player(B).exile.len(), 2)
        }
        9803 | 9815 | 9866 | 9972 | 9984 => {
            let id = enemy!();
            shoot(g, r, id);
            assert_eq!(grave(g, B, enemy), 1)
        }
        9804 => {
            shoot(g, r, x);
            assert_eq!(g.obj(x).controller, B)
        }
        9805 => {
            up(g, r);
            assert_eq!(deck(g) + 2, lib);
            token!("Insect", 1, 1)
        }
        9806 | 9893 => {
            r.next(g);
            r.mana(g, find(g, "Swamp"));
            assert_eq!(g.player(A).pool.total(), 2)
        }
        9807 | 10115 | 10119 => {
            shoot(g, r, host(g));
            assert_eq!(grave(g, A, n), 1);
            if i == 9807 {
                assert_eq!(ex(g, B, enemy), 1)
            }
        }
        9808 => {
            let id = ally!();
            attack!(id);
            block(g, r, id, &[enemy!()]);
            assert_eq!(hh(g, ally), 1)
        }
        9809 | 9849 | 10005 | 10019 | 10113 | 10128 | 10178 => {
            let p = g.obj(host(g)).controller;
            if p == A {
                up(g, r)
            } else {
                other(g, r)
            }
            assert_eq!(
                g.player(p).life,
                if matches!(i, 10019 | 10128) { 38 } else { 39 }
            )
        }
        9810 => {
            cast!(ME);
            assert_eq!(deck(g) + 1, lib);
            assert_eq!(grave(g, A, "Plains"), 1)
        }
        9811 => {
            cast!(BE);
            assert_eq!(plus(g, ally!()), 2);
            submit(
                g,
                Action::PlayLand {
                    back: false,
                    card: g.player(A).hand[0],
                },
            );
            r.settle(g);
            token!("Bear", 2, 2)
        }
        9812 => {
            recast(g, r);
            kill(g, r, ally!());
            combat(g, r);
            assert_eq!(body(g, n), 1)
        }
        9813 => {
            attack!();
            token!("Citizen", 2, 1)
        }
        9816 => {
            up(g, r);
            assert_eq!(grave(g, A, n), 1);
            assert_eq!(controlled(g, A), 18)
        }
        9817 => {
            other(g, r);
            assert_eq!(grave(g, B, enemy), 1)
        }
        9818 => {
            tool(g, r);
            delver(g)
        }
        9819 => {
            other(g, r);
            assert_eq!(grave(g, B, "Mana Confluence"), 1)
        }
        9820 | 9859 | 9908 | 9925 | 9996 => {
            let k = hb(g);
            other(g, r);
            assert_eq!(hb(g), k + if i == 9859 { 3 } else { 2 });
            if i == 9996 {
                assert_eq!(opp(g), 38)
            }
        }
        9822 => {
            assert!(g.obj(x).tapped);
            r.cast(g, B, SH, Some(me));
            assert!(!g.obj(x).tapped)
        }
        9823 | 9827 | 10057 | 10112 | 10187 => {
            other(g, r);
            r.cast(g, B, ME, None);
            match i {
                9823 => assert_eq!(opp(g), 30),
                9827 => assert_eq!(g.obj(x).controller, B),
                10112 => assert_eq!(opp(g), 38),
                _ => assert_eq!(ha(g), before + 1),
            }
        }
        9824 => {
            attack!();
            assert_eq!(opp(g), 36)
        }
        9825 | 10002 => {
            away(g, r);
            r.phase(g, B, Step::Main2);
            assert_eq!(grave(g, B, enemy), 1)
        }
        9826 | 9968 | 10176 => {
            blocked!();
            after(g, r);
            assert_eq!(grave(g, B, enemy), 1)
        }
        9829 | 9832 => {
            cast!(ME);
            assert_eq!(my(g), 38)
        }
        9830 => {
            let id = ally!();
            attack!(id);
            block(g, r, id, &[enemy!()]);
            assert_eq!(grave(g, B, enemy), 1)
        }
        9831 => {
            both!();
            assert_eq!(my(g), 42)
        }
        9833 => {
            attack!();
            token!("Beast", 3, 3)
        }
        9834 => {
            assert_eq!(plus(g, ally!()), 2);
            attack!(ally!());
            assert!(g.obj(enemy!()).tapped)
        }
        9835 => {
            counter(g, x);
            attack!();
            assert_eq!(my(g), 39)
        }
        9836 | 9942 => {
            cast!(ME);
            assert_eq!(opp(g), 39)
        }
        9837 => {
            hit(g, r);
            assert_eq!(opp(g), 37)
        }
        9838 => {
            up(g, r);
            assert_eq!(hh(g, "Ornithopter"), 1)
        }
        9839 => {
            up(g, r);
            token!(ally, 1, 1)
        }
        9840 | 9933 => {
            let u = ally!();
            cast!("Battlegrowth", obj(u));
            assert_eq!(plus(g, u), 1);
            assert_eq!(plus(g, x), 1)
        }
        9841 => {
            up(g, r);
            assert_eq!(stat(g, host(g)), (4, 1))
        }
        9842 => {
            kill(g, r, tok(g, "Pest"));
            end(g, r);
            assert_eq!(ha(g), before + 1)
        }
        9843 => {
            assert_eq!(ex(g, A, "Think Twice"), 1);
            attack!();
            assert_eq!(hh(g, "Think Twice"), 1)
        }
        9844 => {
            up(g, r);
            assert_eq!((plus(g, ally!()), plus(g, enemy!())), (3, 3))
        }

        9845 => {
            let id = equip(g, r);
            cast!(hp);
            assert_eq!(stat(g, id), (3, 3))
        }
        9846 | 10141 => {
            tool(g, r);
            assert_eq!(deck(g) + 1, lib)
        }
        9847 => {
            attack!();
            assert_eq!(plus(g, x), 1);
            attack!();
            assert_eq!(plus(g, x), 2);
            assert!(kw(g, x, FirstStrike))
        }
        9848 => {
            let id = host(g);
            assert_eq!(g.obj(id).damage, 2);
            up(g, r);
            assert!(!g.battlefield.contains(&id))
        }
        9850 => {
            assert_eq!((hb(g), opp(g)), (3, 38))
        }
        9851 => {
            combat(g, r);
            assert_eq!(stat(g, ally!()).0, 4)
        }
        9852 | 9877 => {
            let id = host(g);
            attack!(id);
            block(g, r, id, &[enemy!()]);
            if i == 9852 {
                assert_eq!(plus(g, id), 1)
            } else {
                assert_eq!((stat(g, id), my(g)), ((2, 5), 41))
            }
        }
        9854 => {
            cast!(SH, foe);
            assert_eq!(opp(g), 36)
        }
        9855 => {
            attack!(ally!());
            end(g, r);
            assert_eq!(plus(g, ally!()), 1)
        }
        9856 => {
            recast(g, r);
            combat(g, r);
            assert_eq!(body(g, n), 1)
        }
        9858 | 9959 | 10170 => {
            hit(g, r);
            assert_eq!(grave(g, A, n), 1)
        }
        9860 => {
            end(g, r);
            assert_eq!(my(g), 5);
            up(g, r);
            assert_eq!(opp(g), 35)
        }
        9861 => {
            r.next(g);
            let id = host(g);
            assert_eq!(plus(g, id), 2);
            attack!(id);
            assert_eq!(plus(g, id), 4)
        }
        9862 => {
            counter(g, x);
            hit(g, r);
            assert_eq!(ha(g), before + 2)
        }
        9863 => {
            attack!(ally!());
            assert!(kw(g, ally!(), Menace))
        }
        9864 => {
            assert!(g.obj(enemy!()).tapped);
            other(g, r);
            assert!(g.obj(enemy!()).tapped)
        }
        9865 => {
            defend(g, r);
            r.phase(g, B, Step::Main2);
            assert_eq!(plus(g, x), 1)
        }
        9868 => {
            end(g, r);
            token!("Gargoyle", 1, 1);
            assert!(kw(g, tok(g, "Gargoyle"), Flying))
        }
        9869 => {
            let id = equip(g, r);
            combat(g, r);
            assert_eq!(stat(g, id), (3, 3))
        }
        9870 => {
            recast(g, r);
            up(g, r);
            assert_eq!(ha(g), before + 1)
        }
        9871 => {
            crew(g, r);
            assert_eq!(hh(g, ally), 1)
        }
        9872 | 9945 | 9967 | 10157 => {
            cast!(rot, foe);
            assert_eq!(hb(g), 2);
            match i {
                9872 => assert_eq!(ha(g), 2),
                10157 => assert_eq!(plus(g, x), 2),
                _ => assert_eq!(opp(g), 36),
            }
        }
        9874 => {
            cast!(SH, foe);
            assert_eq!(stat(g, x).0, 3)
        }
        9875 => {
            attack!();
            assert_eq!(tokens(g, n), 1);
            assert_eq!(stat(g, enemy!()).0, -1)
        }
        9876 => {
            let id = tool(g, r);
            block(g, r, id, &[enemy!()]);
            after(g, r);
            assert_eq!(tokens(g, "Food"), 1)
        }
        9878 => {
            attack!();
            block(g, r, x, &[enemy!()]);
            after(g, r);
            assert_eq!(grave(g, A, n), 1);
            up(g, r);
            assert_eq!(hh(g, n), 1)
        }
        9879 => {
            let k = hb(g);
            r.cast(g, B, SH, Some(me));
            assert_eq!(hb(g), k)
        }
        9880 => {
            hit(g, r);
            assert_eq!((my(g), ha(g)), (39, before + 2))
        }
        9882 | 9921 => {
            kill(g, r, x);
            assert!(g.battlefield.contains(&x));
            kill(g, r, x);
            assert_eq!(grave(g, A, n), 1)
        }
        9883 => {
            up(g, r);
            assert_eq!(tokens(g, "Land Mine"), 1)
        }
        9884 => {
            both!();
            assert_eq!(stat(g, x).0, 3)
        }
        9885 => {
            end(g, r);
            assert_eq!(opp(g), 39)
        }
        9886 | 9961 | 10059 => {
            strike(g, r);
            assert_eq!(ha(g), before + 1);
            if i == 9886 {
                assert_eq!(hh(g, "Plains"), 1)
            }
        }
        9888 => {
            blocked!();
            assert_eq!(ex(g, B, enemy), 1);
            kill(g, r, x);
            assert_eq!(body(g, enemy), 1)
        }
        9889 => {
            attack!(ally!());
            after(g, r);
            assert_eq!(ha(g), before + 1)
        }
        9890 => {
            let k = controlled(g, B);
            hit(g, r);
            assert_eq!(controlled(g, B) + 2, k)
        }
        9892 => {
            blocked!();
            assert_eq!(hh(g, n), 1)
        }
        9894 | 10110 | 10184 => {
            match i {
                9894 => up(g, r),
                10110 => cast!(ME),
                _ => hit(g, r),
            }
            assert_eq!(tokens(g, ME), 2)
        }
        9895 => {
            away(g, r);
            assert!(kw(g, x, Trample) && !kw(g, x, Defender))
        }
        9896 => {
            cast!(ME);
            assert_eq!(stat(g, x), (4, 4));
            assert!(kw(g, x, Flying))
        }
        9897 => {
            attack!();
            assert_eq!(stat(g, ally!()), (2, 2))
        }
        9898 => {
            strike(g, r);
            assert_eq!(grave(g, B, BS), 1)
        }
        9899 => {
            assert_eq!(grave(g, B, BS), 1)
        }
        9900 => {
            tool(g, r);
            assert_eq!(grave(g, B, ME), 1)
        }
        9901 => {
            let k = controlled(g, A);
            crew(g, r);
            assert_eq!(controlled(g, A), k + 2);
            assert_eq!(deck(g) + 3, lib)
        }
        9902 => {
            r.next(g);
            assert_eq!(ha(g), 2)
        }
        9903 => {
            attack!();
            assert_eq!(ex(g, A, hp), 1);
            assert_eq!(plus(g, x), 1);
            assert_eq!(my(g), 45)
        }
        9904 => {
            attack!();
            assert_eq!(plus(g, x), 1)
        }
        9905 => {
            attack!();
            assert_eq!(grave(g, A, ally), 1);
            assert_eq!((plus(g, x), ha(g)), (1, before + 2))
        }
        9906 => {
            attack!();
            up(g, r);
            assert_eq!(hb(g), 5);
            assert_eq!(g.player(B).graveyard.len(), 1)
        }
        9907 => {
            r.target = Some(obj(ally!()));
            attack!(ally!());
            assert_eq!(plus(g, ally!()), 1)
        }
        9909 => {
            r.cast(g, B, SH, Some(me));
            assert_eq!(opp(g), 40);
            r.cast(g, B, SH, Some(me));
            assert_eq!(opp(g), 36)
        }
        9910 => {
            end(g, r);
            assert_eq!(grave(g, A, n), 1);
            up(g, r);
            assert_eq!(body(g, n), 1);
            assert_eq!(ex(g, A, OP), 1)
        }
        9912 => {
            tool(g, r);
            token!("Mite", 1, 1)
        }
        9913 => {
            let id = tool(g, r);
            block(g, r, id, &[enemy!()]);
            assert_eq!(ha(g), before + 2)
        }
        9914 => {
            let id = tool(g, r);
            token!("Warrior", 2, 2);
            assert!(kw(g, id, Menace))
        }
        9916 => {
            let id = ally!();
            counter(g, id);
            attack!(id);
            assert_eq!(g.player(A).pool.total(), 2)
        }
        9917 => {
            r.target = Some(obj(ally!()));
            combat(g, r);
            assert_eq!(stat(g, ally!()), (5, 5));
            assert!(kw(g, ally!(), Flying))
        }
        9918 => {
            attack!();
            assert_eq!(ha(g), before + 2)
        }
        9919 | 9934 | 9983 | 10130 => {
            cast!(DV);
            if i == 9919 {
                assert!(!kw(g, x, Defender) && kw(g, x, Vigilance))
            } else {
                assert_eq!(plus(g, x), if i == 9983 { 2 } else { 1 })
            }
            if i == 9934 {
                kill(g, r, x);
                assert_eq!(tokens(g, "Clue"), 1)
            }
        }
        9920 | 9923 | 9932 | 10036 => {
            attack!();
            assert!(
                g.obj(find(
                    g,
                    match i {
                        9923 => "Serra Angel",
                        10036 => CH,
                        _ => ME,
                    }
                ))
                .tapped
            )
        }
        9924 => {
            cast!("Glorious Anthem");
            assert_eq!(plus(g, x), 1)
        }
        9926 => {
            attack!();
            token!("Monkey", 2, 1);
            after(g, r);
            assert_eq!(tokens(g, "Monkey"), 0)
        }
        9927 => {
            other(g, r);
            assert_eq!(opp(g), 36)
        }
        9928 => {
            other(g, r);
            assert_eq!(opp(g), 39)
        }
        9929 => {
            attack!();
            assert_eq!(my(g), 45)
        }
        9930 => {
            g.seat.commanders.push((A, x));
            attack!();
            assert_eq!(plus(g, x), 1)
        }
        9931 => {
            attack!();
            assert_eq!(stat(g, x).0, 4);
            after(g, r);
            assert_eq!(grave(g, B, ME), 1);
            assert_eq!(tokens(g, "Treasure"), 1)
        }
        9935 => {
            let id = ally!();
            counter(g, id);
            attack!(id);
            after(g, r);
            assert_eq!(deck(g) + 1, lib);
            assert!(kw(g, id, Trample))
        }
        9936 => {
            attack!();
            assert_eq!(stat(g, ally!()).0, 3)
        }
        9937 => {
            assert_eq!(ex(g, B, ME), 1);
            kill(g, r, ally!());
            end(g, r);
            assert_eq!(body(g, ME), 1)
        }
        9939 => {
            cast!("Llanowar Elves");
            assert_eq!(ha(g), before)
        }
        9940 | 9971 => {
            other(g, r);
            r.cast(g, B, DV, None);
            if i == 9940 {
                assert_eq!(plus(g, x), 2)
            } else {
                assert_eq!(opp(g), 38)
            }
        }
        9943 => {
            let u = ally!();
            r.target = Some(obj(u));
            grant(g, r, u);
            assert_eq!(stat(g, u), (8, 8))
        }
        9944 => {
            cast!(SH, foe);
            assert_eq!(opp(g), 37)
        }
        9946 => {
            kill(g, r, ally!());
            end(g, r);
            token!("Zombie", 3, 2)
        }
        9947 => {
            let v = host(g);
            let p = g.obj(v).controller;
            r.until(g, |g| g.active == p && g.step == Step::End);
            assert_eq!(g.stack.last().expect("end step trigger").source, x);
            r.settle(g);
            assert!(!g.battlefield.contains(&v));
            assert_eq!(grave(g, p, ally), 1);
            assert_eq!(grave(g, A, n), 1)
        }
        9948 | 10087 => {
            recast(g, r);
            cast!(if i == 9948 { ME } else { BS });
            assert_eq!(hh(g, n), 1)
        }
        9949 => {
            r.next(g);
            assert_eq!((ha(g), my(g)), (before + 2, 39))
        }
        9950 => {
            hit(g, r);
            assert_eq!(g.obj(find(g, ME)).controller, A);
            assert_eq!(g.player(B).exile.len(), 6)
        }
        9951 | 9953 | 10020 | 10092 | 10099 => {
            if i == 10020 {
                away(g, r)
            } else {
                attack!(host(g))
            }
            match i {
                9951 => assert_eq!(my(g), 44),
                9953 => assert_eq!(my(g), 37),
                10020 => assert_eq!(life(g), (42, 38)),
                10092 => assert_eq!(tokens(g, "Treasure"), 1),
                _ => assert_eq!(my(g), 38),
            }
        }
        9952 => {
            cast!(SH, foe);
            assert_eq!(ha(g), before)
        }
        9954 => {
            up(g, r);
            assert_eq!(my(g), 38)
        }
        9955 => {
            hit(g, r);
            assert_eq!(body(g, "Craw Wurm"), 1)
        }
        9956 | 10080 | 10086 | 10173 => {
            r.cast(g, B, SH, Some(me));
            match i {
                9956 => assert_eq!(opp(g), 39),
                10080 => assert_eq!(opp(g), 36),
                10086 => assert_eq!(opp(g), 38),
                _ => assert_eq!(tokens(g, "Elemental"), 1),
            }
        }
        9957 => {
            cast!(SH, foe);
            assert_eq!(my(g), 39);
            cast!(BS);
            assert_eq!(my(g), 37)
        }
        9958 => {
            let id = tok(g, "Army");
            assert_eq!(plus(g, id), 1);
            r.next(g);
            attack!(id);
            assert_eq!(plus(g, id), 2)
        }
        9960 => {
            attack!();
            token!("Warrior", 2, 1)
        }
        9962 => {
            kill(g, r, ally!());
            assert_eq!(life(g), (41, 39));
            assert_eq!(plus(g, x), 1)
        }
        9963 => {
            cast!(DV);
            assert_eq!(stat(g, x), (4, 1))
        }
        9964 => {
            attack!();
            assert_eq!(ex(g, A, BS), 1);
            assert_eq!(tokens(g, "Treasure"), 1)
        }
        9965 => {
            attack!();
            assert_eq!(ex(g, A, n), 1);
            r.next(g);
            attack!(ally!());
            assert!(g.obj(find(g, n)).tapped)
        }
        9966 => {
            kill(g, r, ally!());
            assert_eq!(g.obj(x).controller, B);
            r.phase(g, B, Step::End);
            assert_eq!(opp(g), 32)
        }
        9969 => {
            let k = controlled(g, B);
            r.cast(g, B, SH, Some(me));
            assert_eq!(controlled(g, B) + 1, k)
        }
        9970 => {
            up(g, r);
            assert_eq!(ha(g), before + 1);
            up(g, r);
            assert_eq!(ha(g), before + 4)
        }
        9973 => {
            up(g, r);
            assert_eq!(tokens(g, n), 1)
        }
        9975 => {
            hit(g, r);
            assert_eq!(tokens(g, n), 1)
        }
        9976 => {
            hit(g, r);
            assert_eq!(count(g, &g.player(B).hand, enemy), 1)
        }
        9977 => {
            up(g, r);
            assert_eq!(hh(g, ally), 1);
            assert_eq!(plus(g, x), 1)
        }
        9978 => {
            r.target = Some(obj(enemy!()));
            attack!();
            assert_eq!(ex(g, B, enemy), 1);
            end(g, r);
            assert_eq!(body(g, enemy), 1)
        }
        9979 => {
            hit(g, r);
            token!("Illusion", 1, 1)
        }
        9980 => {
            tool(g, r);
            token!("Angel", 4, 4)
        }
        9981 => {
            attack!(ally!());
            token!("Construct", 2, 1);
            after(g, r);
            assert_eq!(tokens(g, "Construct"), 0)
        }
        9982 | 10146 => {
            let k = controlled(g, A);
            attack!();
            assert_eq!(controlled(g, A) + 1, k);
            if i == 10146 {
                assert_eq!(ha(g), before + 2)
            }
        }
        9985 => {
            cast!(hp);
            end(g, r);
            assert_eq!(body(g, ME), 1)
        }
        9987 => {
            end(g, r);
            token!("Bird", 2, 3)
        }
        9988 => {
            crew(g, r);
            after(g, r);
            assert_eq!(deck(g) + 2, lib);
            assert_eq!(controlled(g, A), 18)
        }
        9989 => {
            let id = ally!();
            r.target = Some(obj(id));
            end(g, r);
            assert_eq!(ex(g, A, ally), 1);
            up(g, r);
            assert_ne!(ally!(), id)
        }
        9990 => {
            r.target = Some(obj(ally!()));
            combat(g, r);
            assert_eq!(deck(g) + 1, lib);
            assert_eq!(g.player(A).graveyard.len(), 1)
        }
        9991 => {
            attack!();
            assert_eq!(ex(g, A, CH) + ex(g, B, CH), 1);
            assert_eq!(body(g, CH), 1)
        }
        9992 => {
            up(g, r);
            token!("Elf", 1, 1);
            assert_eq!(hb(g), 4)
        }
        9993 => {
            attack!(ally!());
            after(g, r);
            assert!(g
                .battlefield
                .iter()
                .filter(|&&u| g.obj(u).card.name == "Swamp")
                .all(|&u| g.obj(u).tapped == (g.obj(u).controller == B)))
        }
        9994 => {
            other(g, r);
            assert_eq!(g.player(B).graveyard.len(), 1)
        }
        9995 => {
            up(g, r);
            assert_eq!(plus(g, x), 1)
        }
        9998 | 10016 => {
            let id = g.player(A).hand[0];
            let act=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Cast{choices,..}if choices.x==2&&choices.targets.iter().flatten().any(|t|*t==foe))).expect("X = 2");
            submit(g, act);
            r.settle(g);
            if i == 9998 {
                assert_eq!(plus(g, x), 2)
            } else {
                assert_eq!(opp(g), 36)
            }
        }
        9999 => {
            attack!(ally!());
            let id = find(g, ME);
            assert!(g.obj(id).tapped && kw(g, id, Indestructible))
        }
        10000 => {
            end(g, r);
            assert_eq!(tokens(g, "Wolf"), 0);
            r.next(g);
            end(g, r);
            token!("Wolf", 3, 3)
        }
        10001 => {
            cast!("Tidehollow Sculler");
            assert_eq!(stat(g, x), (4, 4));
            assert!(kw(g, x, Flying))
        }
        10003 => {
            attack!();
            assert_eq!(stat(g, x), (5, 5));
            assert!(kw(g, x, Flying))
        }
        10004 => {
            assert_eq!(ha(g), 2);
            let k = controlled(g, B);
            attack!();
            assert_eq!(controlled(g, B) + 1, k)
        }
        10007 => {
            assert_eq!(grave(g, B, enemy), 1);
            cast!("Jace, Memory Adept");
            end(g, r);
            assert_eq!(opp(g), 38)
        }
        10008 => {
            assert_eq!(g.player(B).library.len(), 22);
            let taken = g
                .battlefield
                .iter()
                .filter(|&&u| {
                    g.obj(u).owner == B
                        && g.obj(u).controller == A
                        && g.obj(u).card.name == "Island"
                })
                .count();
            assert!(taken > 0);
            assert_eq!(taken + g.player(B).exile.len(), 4)
        }
        10009 => {
            attack!(ally!());
            assert!(kw(g, ally!(), Deathtouch));
            after(g, r);
            assert_eq!(ha(g), before + 1)
        }
        10010 => {
            attack!();
            assert!(g.obj(enemy!()).tapped);
            other(g, r);
            assert!(g.obj(enemy!()).tapped)
        }
        10011 => {
            shoot(g, r, x);
            assert_eq!(ha(g), before + 1)
        }
        10012 => {
            let k = g.player(A).exile.len();
            assert!(k > 0);
            end(g, r);
            assert_eq!(g.player(A).exile.len() + 1, k);
            assert_eq!(controlled(g, A), 18)
        }
        10015 => {
            end(g, r);
            assert_eq!(ha(g), before + 1)
        }
        10017 => {
            kill(g, r, enemy!());
            assert_eq!(opp(g), 39)
        }
        10018 => {
            cast!("Lightning Bolt", foe);
            assert_eq!(hb(g), 3)
        }
        10021 => {
            hit(g, r);
            assert_eq!(plus(g, x), 2)
        }
        10022 => {
            r.next(g);
            cast!(ME);
            cast!(ME);
            attack!(x);
            after(g, r);
            assert_eq!(ha(g), 2)
        }
        10023 => {
            shoot(g, r, ally!());
            assert_eq!(plus(g, x), 1)
        }
        10024 => {
            defend(g, r);
            assert_eq!(my(g), 42)
        }
        10025 | 10048 | 10190 => {
            hit(g, r);
            assert_eq!(hh(g, n), 1)
        }
        10026 => {
            blocked!();
            after(g, r);
            assert_eq!(ex(g, B, enemy), 1)
        }
        10027 | 10122 => {
            other(g, r);
            r.cast(g, B, rot, Some(me));
            if i == 10027 {
                assert_eq!(hh(g, BE), 1);
                assert_eq!(grave(g, A, n), 1)
            } else {
                assert_eq!(my(g), 42);
                assert_eq!(ha(g), 1)
            }
        }
        10028 | 10094 | 10159 | 10195 | 10196 | 10197 | 10202 => {
            match i {
                10197 => shoot(g, r, x),
                10202 => {
                    kill(g, r, ally!());
                    end(g, r)
                }
                _ => hit(g, r),
            }
            delver(g)
        }
        10029 => {
            assert!(g.can_block(enemy!(), x));
            attack!();
            assert!(!g.can_block(enemy!(), x))
        }
        10030 => {
            assert!(g.known_hand(A, B).is_empty());
            blocked!();
            assert_eq!(g.known_hand(A, B).len(), hb(g))
        }
        10031 => {
            assert_eq!(g.player(B).graveyard.len(), 3);
            up(g, r);
            assert_eq!(g.player(B).graveyard.len(), 2);
            assert!(g.battlefield.iter().any(|&u| g.obj(u).controller == A
                && g.characteristics(u).types.has_subtype("Phyrexian")))
        }
        10032 => {
            attack!(x);
            after(g, r);
            assert_eq!(ex(g, A, hp), 1);
            up(g, r);
            assert_eq!(my(g), 45);
            assert_eq!(ex(g, A, hp), 1)
        }
        10033 => {
            attack!(ally!());
            assert_eq!(grave(g, A, ally), 1)
        }
        10034 => {
            recast(g, r);
            flash(g, r);
            assert!(g.obj(find(g, n)).tapped)
        }
        10035 => {
            up(g, r);
            assert_eq!(g.obj(*g.player(B).library.first().unwrap()).card.name, ME)
        }
        10037 => {
            kill(g, r, ally!());
            end(g, r);
            assert_eq!(plus(g, x), 1)
        }
        10038 => {
            up(g, r);
            assert_eq!(plus(g, ally!()), 1);
            r.phase(g, A, Step::Main1);
            attack!(ally!());
            assert_eq!(grave(g, A, n), 1)
        }
        10039 => {
            up(g, r);
            assert_eq!(ha(g), before + 1)
        }
        10040 => {
            other(g, r);
            assert_eq!(opp(g), 39)
        }
        10041 => {
            assert_eq!(body(g, ME), 1);
            end(g, r);
            assert_eq!(ha(g), before + 1)
        }
        10042 => {
            attack!(host(g));
            assert_eq!(deck(g) + 1, lib)
        }
        10046 => {
            attack!();
            assert_eq!(plus(g, x), 1);
            assert_eq!(deck(g) + 2, lib)
        }
        10047 => {
            hit(g, r);
            assert_eq!(life(g), (39, 37))
        }
        10049 => {
            attack!(ally!());
            end(g, r);
            assert_eq!((opp(g), hb(g)), (36, 3))
        }
        10050 | 10078 => {
            hit(g, r);
            assert_eq!(g.obj(find(g, CH)).controller, A)
        }
        10051 => {
            kill(g, r, ally!());
            end(g, r);
            token!("Devil", 2, 2)
        }
        10052 => {
            assert_eq!(tokens(g, "Clue"), 1);
            cast!(DV);
            assert_eq!(life(g), (41, 39))
        }
        10053 => {
            end(g, r);
            assert_eq!(my(g), 3)
        }
        10055 => {
            let u = tool(g, r);
            assert!(kw(g, u, Deathtouch));
            assert_eq!(life(g), (42, 38))
        }
        10056 => {
            away(g, r);
            assert_eq!(opp(g), 39)
        }
        10058 => {
            let id = ally!();
            attack!(id);
            block(g, r, id, &[enemy!()]);
            assert_eq!(stat(g, enemy!()), (3, 3))
        }
        10060 => {
            attack!();
            assert_eq!(grave(g, B, ME), 1)
        }
        10061 => {
            cast!("Bill Potts");
            assert_eq!(ha(g), before)
        }
        10062 => {
            attack!();
            assert_eq!(grave(g, A, n), 1)
        }
        10063 => {
            cast!(SH, foe);
            assert_eq!(my(g), 38)
        }
        10064 => {
            cast!(BS);
            assert_eq!(my(g), 34)
        }
        10065 => {
            blocked!();
            assert_eq!(grave(g, B, BS), 1)
        }
        10066 => {
            attack!();
            assert_eq!(body(g, ME), 1)
        }
        10067 => {
            let u = tool(g, r);
            assert!(!g.obj(u).tapped);
            assert_eq!(g.obj(*g.player(A).library.first().unwrap()).card.name, SH)
        }
        10068 => {
            cast!(BS);
            assert!(kw(g, ally!(), Lifelink))
        }
        10069 => {
            assert_eq!(tokens(g, "Mutant"), 2);
            attack!();
            assert_eq!((plus(g, x), plus(g, ally!())), (1, 1))
        }
        10070 => {
            combat(g, r);
            assert_eq!(plus(g, ally!()), 1)
        }
        10071 => {
            kill(g, r, enemy!());
            assert_eq!(my(g), 43)
        }
        10072 => {
            hit(g, r);
            assert_eq!(g.obj(*g.player(A).library.last().unwrap()).card.name, n)
        }
        10073 => {
            cast!(ME);
            assert_eq!(plus(g, tok(g, "Army")), 2)
        }
        10074 => {
            hit(g, r);
            assert_eq!(g.player(A).pool.counts(), [0, 0, 0, 3, 3, 0])
        }
        10075 => {
            let k = controlled(g, A);
            tool(g, r);
            assert_eq!((controlled(g, A) + 1, ha(g)), (k, before + 1))
        }
        10076 => {
            attack!(x);
            after(g, r);
            assert_eq!(plus(g, x), 1);
            r.cast(g, B, SH, Some(me));
            assert_eq!(opp(g), 36)
        }
        10077 => {
            shoot(g, r, x);
            assert_eq!(grave(g, B, enemy), 1)
        }
        10082 => {
            let id = host(g);
            assert_eq!(plus(g, id), 1);
            attack!(id);
            assert_eq!(plus(g, id), 2)
        }
        10083 => {
            let k = hb(g);
            other(g, r);
            assert_eq!((opp(g), hb(g)), (38, k + 3))
        }
        10084 => {
            blocked!();
            assert_eq!(stat(g, x).0, 5)
        }
        10088 => {
            other(g, r);
            assert_eq!(grave(g, B, enemy), 1);
            up(g, r);
            assert_eq!(body(g, ME), 1)
        }
        10089 => {
            r.next(g);
            assert_eq!(life(g), (42, 38))
        }
        10090 => {
            assert_eq!(my(g), 43);
            shoot(g, r, x);
            assert_eq!(my(g), 46)
        }
        10091 => {
            let u = equip(g, r);
            away(g, r);
            let v = enemy!();
            block(g, r, v, &[u]);
            r.phase(g, B, Step::Main2);
            r.phase(g, A, Step::Main1);
            other(g, r);
            assert!(g.obj(v).tapped && g.battlefield.contains(&v))
        }
        10093 => {
            other(g, r);
            assert_eq!(g.player(B).pool.total(), 3)
        }
        10095 => {
            attack!();
            assert_eq!(g.obj(*g.player(A).library.first().unwrap()).card.name, SH)
        }
        10096 => {
            r.target = Some(obj(x));
            combat(g, r);
            assert_eq!(plus(g, x), 1);
            kill(g, r, ally!());
            token!("Soldier", 1, 1)
        }
        10097 => {
            tool(g, r);
            token!("Knight", 2, 2);
            assert!(kw(g, tok(g, "Knight"), Vigilance))
        }
        10098 => {
            attack!();
            assert_eq!(stat(g, enemy!()), (1, 1))
        }
        10100 => {
            attack!();
            assert_eq!(stat(g, x), (6, 6))
        }
        10101 | 10200 => {
            strike(g, r);
            assert_eq!(deck(g) + 1, lib);
            assert_eq!(grave(g, A, "Plains"), 1)
        }
        10102 => {
            hit(g, r);
            assert_eq!(grave(g, B, enemy), 1)
        }
        10103 => {
            hit(g, r);
            assert_eq!(hb(g), 5);
            assert_eq!(g.player(B).graveyard.len(), 1)
        }
        10104 => {
            recast(g, r);
            lead(g, r);
            assert_eq!(body(g, n), 1)
        }
        10105 => {
            assert_eq!(lib, 20);
            assert!(ha(g) > 0);
            attack!();
            assert_eq!(deck(g), 14)
        }
        10106 => {
            both!();
            assert_eq!(stat(g, ally!()).0, 3);
            assert!(kw(g, ally!(), Menace))
        }
        10107 => {
            crew(g, r);
            assert_eq!(deck(g) + 2, lib);
            assert_eq!(grave(g, A, "Plains"), 1)
        }
        10108 | 10192 => {
            recast(g, r);
            cast!(DV);
            if i == 10108 {
                cast!("Think Twice");
                assert!(g.obj(find(g, n)).tapped)
            } else {
                assert_eq!(g.obj(find(g, n)).counters.values().sum::<i32>(), 1)
            }
        }
        10109 => {
            cast!(ME);
            assert_eq!(ha(g), 2);
            end(g, r);
            assert_eq!(ha(g), 0)
        }
        10111 => {
            r.cast(g, B, SH, Some(me));
            assert_eq!(opp(g), 39)
        }
        10116 => {
            combat(g, r);
            assert!(g.battlefield.iter().any(|&id| g.obj(id).token
                && g.obj(id).attached_to.is_some()
                && g.characteristics(id).types.has_subtype("Role")))
        }
        10117 => {
            end(g, r);
            assert_eq!(my(g), 43);
            attack!();
            end(g, r);
            assert_eq!(opp(g), 31)
        }
        10118 => {
            let id = tool(g, r);
            assert_eq!(grave(g, A, "Forest"), 1);
            assert!(kw(g, id, Trample))
        }
        10120 => {
            r.target = Some(obj(ally!()));
            combat(g, r);
            assert_eq!(plus(g, ally!()), 1);
            assert!(kw(g, ally!(), Trample))
        }
        10121 => {
            attack!(host(g));
            assert_eq!(grave(g, A, ally), 1)
        }
        10123 => {
            attack!();
            assert_eq!(opp(g), 38)
        }
        10124 => {
            tap(g, r);
            assert_eq!(grave(g, A, "Swamp"), 1);
            assert_eq!(hh(g, n), 1)
        }
        10125 => {
            recast(g, r);
            cast!(hp);
            end(g, r);
            assert_eq!(body(g, n), 1)
        }
        10126 => {
            shoot(g, r, x);
            assert_eq!(tokens(g, n), 1)
        }
        10127 => {
            assert_eq!(tokens(g, "Kor"), 4);
            combat(g, r);
            assert!(kw(g, x, Indestructible));
            assert_eq!(stat(g, x).0, 4)
        }
        10129 => {
            tool(g, r);
            token!("Dryad", 1, 1)
        }
        10131 => {
            attack!(ally!());
            assert!(kw(g, ally!(), Trample) && kw(g, ally!(), Indestructible))
        }
        10132 => {
            end(g, r);
            assert_eq!(g.player(A).graveyard.len(), 1)
        }
        10133 => {
            cast!(SH, foe);
            assert_eq!(tokens(g, n), 1);
            end(g, r);
            assert_eq!(tokens(g, n), 0)
        }
        10134 => {
            hit(g, r);
            assert_eq!(hh(g, ME), 1)
        }
        10135 => {
            up(g, r);
            assert_eq!(ha(g), before + 1)
        }
        10136 => {
            r.target = Some(obj(ally!()));
            combat(g, r);
            assert!(kw(g, ally!(), Haste))
        }
        10137 => {
            strike(g, r);
            token!("Wolf", 2, 2);
            assert_eq!(g.player(B).graveyard.len(), 10)
        }
        10138 => {
            strike(g, r);
            assert_eq!(hb(g), 3);
            assert!(g
                .battlefield
                .iter()
                .filter(|&&id| g.obj(id).controller == A && !g.is_creature(id))
                .all(|&id| !g.obj(id).tapped))
        }
        10139 => {
            strike(g, r);
            assert_eq!((opp(g), ha(g)), (34, before + 1))
        }
        10140 => {
            strike(g, r);
            assert_eq!((my(g), hh(g, ME)), (43, 1))
        }
        10143 => {
            assert_eq!(tokens(g, "Vibranium"), 1);
            cast!("Blinkmoth Urn");
            assert_eq!(plus(g, x), 2)
        }
        10144 => {
            attack!();
            assert_eq!(stat(g, x), (3, 3));
            assert!(kw(g, x, Indestructible))
        }
        10147 => {
            attack!();
            assert_eq!((hb(g), plus(g, x)), (4, 1))
        }
        10149 => {
            r.cast(g, B, SH, Some(me));
            assert_eq!(deck(g) + 1, lib);
            token!("Soldier", 1, 1)
        }
        10150 => {
            attack!(ally!());
            after(g, r);
            assert_eq!(ha(g), before + 1);
            up(g, r);
            token!("Thopter", 1, 1)
        }
        10151 => {
            other(g, r);
            let id = g
                .battlefield
                .iter()
                .find(|&&c| g.obj(c).controller == B && g.obj(c).card.name == "Island")
                .copied()
                .unwrap();
            r.mana(g, id);
            assert_eq!(my(g), 41)
        }
        10153 => {
            cast!(hp);
            cast!(hp);
            assert_eq!(my(g), 55)
        }
        10154 => {
            tool(g, r);
            assert_eq!(grave(g, A, n), 1);
            assert_eq!(opp(g), 38)
        }
        10156 => {
            tool(g, r);
            assert_eq!(ha(g), before + 1);
            assert_ne!(hh(g, "Plains"), 1)
        }
        10158 => {
            tool(g, r);
            assert_eq!(grave(g, A, SH), 1)
        }
        10160 => {
            let k = g.player(B).exile.len();
            attack!();
            assert_eq!(g.player(B).exile.len(), k + 20)
        }
        10161 => {
            attack!(ally!());
            assert_eq!(stat(g, ally!()).0, 6);
            assert!(kw(g, ally!(), FirstStrike))
        }
        10162 => {
            counter(g, ally!());
            attack!();
            assert_eq!(body(g, ME), 1)
        }
        10163 => {
            cast!(ME);
            assert_eq!(ha(g), before)
        }
        10164 => {
            assert_eq!(ex(g, A, CH), 1);
            blocked!();
            assert_eq!(stat(g, x).1, 10)
        }
        10165 => {
            assert_eq!(before, 2);
            cast!("Craw Wurm");
            assert_eq!(ha(g), 2)
        }
        10166 => {
            other(g, r);
            assert_eq!(opp(g), 39);
            up(g, r);
            assert_eq!(my(g), 39)
        }
        10167 => {
            end(g, r);
            token!("Construct", 2, 2)
        }
        10168 => {
            attack!();
            token!("Dragon", 6, 6)
        }
        10169 => {
            use_ability(g, r, ally!(), x);
            combat(g, r);
            token!("Elemental", 3, 1);
            end(g, r);
            assert_eq!(tokens(g, "Elemental"), 0)
        }
        10172 => {
            up(g, r);
            assert_eq!(my(g), 41)
        }
        10175 => {
            attack!(x);
            assert_eq!(grave(g, A, "Cantor of the Refrain"), 1)
        }
        10177 => {
            let k = g
                .battlefield
                .iter()
                .filter(|&&id| g.obj(id).controller == A && g.obj(id).tapped)
                .count();
            assert!(k > 0);
            up(g, r);
            assert_eq!(stat(g, x).0, 1 + k as i32)
        }
        10179 => {
            combat(g, r);
            assert_eq!(plus(g, tok(g, "Army")), 2)
        }
        10180 => {
            hit(g, r);
            assert_eq!(body(g, "Raging Goblin"), 1)
        }
        10181 => {
            attack!(ally!());
            token!("Rabbit", 1, 1);
            assert!(g.obj(tok(g, "Rabbit")).tapped)
        }
        10185 => {
            hit(g, r);
            assert_eq!(deck(g) + 2, lib);
            assert_eq!(grave(g, A, BE), 1);
            token!("Horror", 3, 2)
        }
        10188 => {
            hit(g, r);
            assert_eq!(plus(g, x), 1)
        }
        10189 => {
            cast!(SH, foe);
            assert_eq!(stat(g, ally!()).0, 3)
        }
        10191 => {
            attack!();
            assert_eq!(body(g, ME), 1)
        }
        10193 => {
            combat(g, r);
            assert_eq!(plus(g, ally!()), 4);
            assert!(kw(g, ally!(), Flying))
        }
        10194 => {
            r.cast(g, B, hp, None);
            assert_eq!(life(g), (41, 44))
        }
        10198 => {
            end(g, r);
            assert_eq!(ha(g), 1);
            assert_eq!(controlled(g, A), 16)
        }
        10199 => {
            let k = hb(g);
            cast!("Tidehollow Strix");
            assert_eq!(hb(g), k + 1)
        }
        10201 => {
            hit(g, r);
            token!("Griffin", 2, 2)
        }
        10203 => {
            cast!(BS);
            assert!(kw(g, x, FirstStrike));
            r.next(g);
            attack!(x);
            after(g, r);
            assert_eq!(plus(g, x), 1)
        }

        _ => panic!("missing case {i}"),
    }
}
