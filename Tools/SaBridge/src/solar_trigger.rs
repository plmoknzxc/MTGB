//! Batch 201. Resolve the client cast, then play through the triggering event.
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
                if matches!(self.i, 12152 | 12458 | 12581 | 12646 | 12664) =>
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
            Decision::PickTargets { options, max, .. }
                if max > 0 && self.target.is_some_and(|v| options.contains(&v)) =>
            {
                Action::PickTargets {
                    targets: vec![self.target.unwrap()],
                }
            }
            Decision::PickCards {
                mut options, max, ..
            } => {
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
            } => Action::yes(
                (p == A || matches!(self.i, 12528 | 12529 | 12540 | 12668 | 12669)) && self.accept,
            ),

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
    let mut act = practice::bot(&g, A);
    if matches!(act,Action::Activate{source,..} if matches!(g.obj(source).card.name.as_str(),TERR|MAP))
    {
        submit(&mut g, act);
        Run::new(index(row)).settle(&mut g);
        act = practice::bot(&g, A);
    }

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
fn use_ability(g: &mut Game, r: &mut Run, id: ObjectId, on: ObjectId) {
    let a=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets.is_empty()||choices.targets.iter().flatten().any(|&t|t==Target::Object(on)))).expect("legal activation");
    submit(g, a);
    r.settle(g);
}
fn controlled(g: &Game, p: PlayerId) -> usize {
    g.battlefield
        .iter()
        .filter(|&&c| g.obj(c).controller == p)
        .count()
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
const BA: &str = "Rumbling Baloth";
const HP: &str = "Whitesun's Passage";
const FOREST: &str = "Forest";
const MAP: &str = "Expedition Map";
const TERR: &str = "Terramorphic Expanse";
const WING: &str = "Storm Crow";
fn counter(g: &Game, c: ObjectId, k: CounterKind) -> i32 {
    *g.obj(c).counters.get(&k).unwrap_or(&0)
}

fn land(g: &mut Game, r: &mut Run, p: PlayerId) {
    let card = *g
        .player(p)
        .hand
        .iter()
        .find(|&&id| g.obj(id).card.name == FOREST)
        .unwrap();
    submit(g, Action::PlayLand { card, back: false });
    r.settle(g)
}
fn activate_card(g: &mut Game, r: &mut Run, p: PlayerId, c: ObjectId) {
    let act = g
        .legal_actions_of_card(p, c)
        .into_iter()
        .find(|a| matches!(a, Action::Activate { .. }))
        .expect("ability");
    submit(g, act);
    r.settle(g)
}
const RA: &str = "Raise the Alarm";
const WALL: &str = "Wall of Stone";
const ANT: &str = "Glorious Anthem";
const DS: &str = "Disenchant";
fn by(g: &Game, n: &str, p: PlayerId) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == n && g.obj(id).controller == p)
        .expect(n)
}
fn library(g: &Game, p: PlayerId) -> &str {
    &g.obj(*g.player(p).library.last().unwrap()).card.name
}
pub(super) fn prepare(g: &mut Game, row: &Value) {
    let i = index(row);
    if i == 12540 {
        let id = find(g, BE);
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
        g.refresh()
    }
    if matches!(i, 12610 | 12611) {
        let id = find(g, OP);
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
        g.refresh()
    }
    if matches!(i, 12612 | 12613) {
        let mut db =
            practice::catalog_db(&["Name:Test Cog\nManaCost:1\nTypes:Artifact Contraption\n"]);
        g.set_contraption_deck(A, vec![db.get("Test Cog").unwrap()]);
        assert_eq!(g.contraption_deck_len(A), 1)
    }
}
pub(super) fn activate(mut game: Game, row: &Value, _frames: &mut Vec<Value>, _replies: &[Value]) {
    let i = index(row);
    let g = &mut game;
    let r = &mut Run::new(i);
    let n = row["name"].as_str().unwrap();
    let id = g.player(A).hand[0];
    match i {
        12283 => {
            let host = find(g, BE);
            let mut spell = Action::cast(id, vec![Target::Object(host)]);
            if let Action::Cast { choices, .. } = &mut spell {
                choices.bestow = true
            }
            submit(g, spell);
            r.settle(g);
            assert_eq!(stat(g, host), (5, 5));
            r.attack(g, A, &[host], Target::Player(B));
            r.phase(g, A, Step::Main2);
            assert_eq!(hand(g, A), 1);
            r.cast(g, B, M, Some(Target::Object(host)));
            assert_eq!(stat(g, find(g, n)), (3, 3))
        }
        12472..=12474 | 12604 => {
            r.cast(g, A, n, None);
            assert_eq!(count(g, &g.battlefield, "Darksteel Ingot"), 1);
            assert_eq!(life(g), if i == 12604 { (43, 40) } else { (40, 40) });
            if i == 12472 {
                assert_eq!(count(g, &g.battlefield, OP), 1)
            }
            if i == 12474 {
                assert_eq!(count(g, &g.battlefield, BS), 1)
            }
        }
        12593 => {
            r.cast(g, A, n, None);
            assert_eq!(grave(g, A, BE) + grave(g, A, OP), 2);
            assert!(g.stack.is_empty())
        }
        12323..=12334 | 12162 => {
            let a = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..}if choices.face_down))
                .expect("morph");
            submit(g, a);
            r.settle(g);
            let x = source(g, row);
            assert!(g.is_face_down(x));
            assert_eq!(stat(g, x), (2, 2));
            if i == 12328 {
                r.next(g);
                r.attack(g, A, &[x], Target::Player(B));
                assert!(g.obj(x).tapped)
            }
            if i == 12333 {
                submit(g, Action::Pass);
                submit(
                    g,
                    Action::cast(g.player(B).hand[1], vec![Target::Player(A)]),
                );
                if g.pending().player() == Some(B) {
                    submit(g, Action::Pass)
                }
            }
            if matches!(i, 12323 | 12326) {
                r.target = Some(Target::Object(find(g, OP)))
            }
            if i == 12330 {
                r.target = Some(Target::Object(by(g, "Swamp", B)))
            }
            if matches!(i, 12324 | 12327 | 12329 | 12331 | 12334) {
                r.target = Some(Target::Object(find(g, BE)))
            }
            activate_card(g, r, A, x);
            assert!(!g.is_face_down(x));
            match i {
                12162 => assert_eq!(stat(g, x), (5, 5)),
                12323 => assert_eq!(grave(g, B, OP), 1),
                12324 => assert!(protected(g, find(g, BE))),
                12325 => assert_eq!(grave(g, B, ANT), 1),
                12326 => assert_eq!(count(g, &g.player(B).hand, OP), 1),
                12327 => assert_eq!((count(g, &g.player(A).hand, BE), plus(g, x)), (1, 1)),
                12328 => assert!(!g.obj(x).tapped),
                12329 => assert!(kw(g, find(g, BE), Keyword::Hexproof)),
                12330 => assert_eq!(grave(g, B, "Swamp"), 1),
                12331 => assert_eq!(grave(g, B, BE), 1),
                12332 => assert_eq!(life(g).1, 38),
                12333 => assert_eq!((life(g).0, grave(g, B, SH)), (40, 1)),
                12334 => assert!(kw(g, find(g, BE), Keyword::FirstStrike)),
                _ => unreachable!(),
            }
        }
        12397..=12399 => {
            r.phase(g, B, Step::Main1);
            r.cast(g, B, "Mind Rot", Some(Target::Player(A)));
            match i {
                12397 => assert_eq!(count(g, &g.player(A).hand, n), 1),
                12398 => {
                    assert_eq!(grave(g, A, n), 1);
                    r.phase(g, B, Step::End);
                    assert_eq!(plus(g, find(g, n)), 1)
                }
                _ => assert_eq!((grave(g, A, n), life(g).0), (1, 43)),
            }
        }
        12468 | 12471 => {
            activate_card(g, r, A, id);
            assert_eq!(grave(g, A, n), 1);
            assert_eq!(hand(g, A), 1);
            let host = find(g, BE);
            assert!(kw(g, host, Keyword::Flying));
            r.phase(g, B, Step::Main1);
            assert_eq!(kw(g, host, Keyword::Flying), i == 12468)
        }
        _ => (),
    }
}
fn protected(g: &Game, x: ObjectId) -> bool {
    g.card_view(x)
        .keywords
        .iter()
        .any(|k| matches!(k, Keyword::Protection(_) | Keyword::ProtectionFrom(..)))
}
pub(super) fn pick(g: &Game, row: &Value, m: &practice::Menu, s: &Selection) -> Option<usize> {
    let i = index(row);
    if i == 12595 {
        if let Some(k) = m.choices.iter().position(|c| c.label == "人类") {
            return Some(k);
        }
    }
    if i == 12364 {
        if let Some(k) = m.choices.iter().position(|c| {
            matches!(&c.answer,Answer::Submit(Action::Cast{choices,..})if choices.x==2)
                || c.label == "2"
                || c.label == "X = 2"
        }) {
            return Some(k);
        }
    }
    if i == 12646 {
        if let Some(k) = m
            .choices
            .iter()
            .position(|c| matches!(c.answer, Answer::Arrange(_, 1)))
        {
            return Some(k);
        }
    }
    if i == 12593 {
        if let Some(k) = m
            .choices
            .iter()
            .position(|c| matches!(c.answer,Answer::PickNewTarget(t)if !s.new_targets.contains(&t)))
        {
            return Some(k);
        }
        if let Some(k) = m.choices.iter().position(
            |c| matches!(&c.answer,Answer::Submit(Action::Cast{choices,..})if choices.times==2),
        ) {
            return Some(k);
        }
    }
    if matches!(i, 12171 | 12472..=12474 | 12604) {
        if let Some(k) = m
            .choices
            .iter()
            .position(|c| matches!(c.answer, Answer::Pay(_)))
        {
            return Some(k);
        }
        if let Some(k)=m.choices.iter().position(|c|matches!(c.answer,Answer::Toggle(id) if matches!(g.obj(id).card.name.as_str(),"Darksteel Ingot"|CH) && !s.cards.contains(&id))){return Some(k)}
        if s.payment.is_some() {
            if let Some(k) = m.choices.iter().position(|c| c.key == "ok") {
                return Some(k);
            }
        }
    }
    if s.hand_menu.is_some() {
        let kick = matches!(i,12057..=12065|12081|12082|12107|12167..=12171|12172|12179|12231|12253|12274|12583);
        if let Some(k)=m.choices.iter().position(|c|matches!(&c.answer,Answer::Submit(Action::Cast{choices,..})if !choices.face_down&&choices.alt.is_none()&&!choices.bestow&&choices.kicked==kick&&(i!=12593||choices.times==2))){return Some(k)}
    }
    let preferred = match i {
        12042 | 12061 | 12081 | 12101 | 12138 | 12167 | 12169 | 12182 | 12235 | 12258 | 12268
        | 12461 | 12475 | 12596 | 12603 | 12611 => OP,
        12050 | 12165 | 12634 | 12635 => FOREST,
        12057 | 12107 => "Swamp",
        12058 | 12062 => BS,
        12159
        | 12163
        | 12164
        | 12166
        | 12172
        | 12213
        | 12217
        | 12239
        | 12248
        | 12251
        | 12261
        | 12436..=12439
        | 12444
        | 12540
        | 12641
        | 12672
        | 12673 => BE,
        12276 | 12277 => ME,
        12646 => BA,
        12627 => "Gigantosaurus",
        _ => "",
    };
    for &id in &g.battlefield {
        if g.obj(id).card.name == preferred
            && (!matches!(i, 12057 | 12107) || g.obj(id).controller == B)
            && !s.new_targets.contains(&Target::Object(id))
            && !s.cards.contains(&id)
        {
            if let Some(k) = m
                .choices
                .iter()
                .position(|c| c.key == format!("card:{}", id.0 + 1))
            {
                return Some(k);
            }
        }
    }
    if let Some(k) = m.choices.iter().position(|c| c.key == "player:2") {
        return Some(k);
    }
    if s.cards.is_empty() || i == 12593 {
        if let Some(k) = m.choices.iter().position(|c| {
            matches!(c.answer,Answer::Toggle(id)if !s.cards.contains(&id)) || c.key == "yes"
        }) {
            return Some(k);
        }
    }
    None
}

pub(super) fn resolved(game: &Game, row: &Value) {
    let i = index(row);
    let n = row["name"].as_str().unwrap();
    let mut copy = game.clone();
    let g = &mut copy;
    let r = &mut Run::new(i);
    r.settle(g);
    if i == 12646 {
        assert_eq!(
            (grave(g, A, n), grave(g, B, BA), grave(g, A, "Plains")),
            (1, 1, 2)
        );
        return;
    }
    let x = source(g, row);
    let foe = Target::Player(B);
    let me = Target::Player(A);
    let obj = Target::Object;
    let ha = |g: &Game| hand(g, A);
    let hb = |g: &Game| hand(g, B);
    let hh = |g: &Game, p, n: &str| count(g, &g.player(p).hand, n);
    let body = |g: &Game, n: &str| count(g, &g.battlefield, n);
    let ex = |g: &Game, p, n: &str| count(g, &g.player(p).exile, n);
    let my = |g: &Game| life(g).0;
    let opp = |g: &Game| life(g).1;
    let other = |g: &mut Game, r: &mut Run| r.phase(g, B, Step::Main1);
    let after = |g: &mut Game, r: &mut Run| r.phase(g, A, Step::Main2);
    let end = |g: &mut Game, r: &mut Run| r.phase(g, A, Step::End);
    let combat = |g: &mut Game, r: &mut Run| r.phase(g, A, Step::BeginCombat);
    let swing = |g: &mut Game, r: &mut Run| {
        r.next(g);
        r.attack(g, A, &[x], foe)
    };
    let hit = |g: &mut Game, r: &mut Run| {
        swing(g, r);
        after(g, r)
    };
    let kill = |g: &mut Game, r: &mut Run, id| r.cast(g, B, M, Some(obj(id)));
    let shoot = |g: &mut Game, r: &mut Run, id| r.cast(g, B, SH, Some(obj(id)));
    let minus = |g: &Game, id| counter(g, id, CounterKind::M1M1);
    let host = |g: &Game| g.obj(x).attached_to.unwrap();
    let grounds = |g: &Game| {
        g.battlefield
            .iter()
            .filter(|&&id| g.obj(id).controller == A && g.obj(id).tapped)
            .count()
    };
    macro_rules! ally {
        () => {
            find(g, BE)
        };
    }
    macro_rules! enemy {
        () => {
            find(g, OP)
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
    macro_rules! blocked {
        ($card:expr) => {{
            swing(g, r);
            block(g, r, x, &[find(g, $card)])
        }};
    }
    macro_rules! aim {
        ($id:expr) => {
            r.target = Some(obj($id))
        };
    }
    macro_rules! sac {
        ($id:expr) => {
            activate_card(g, r, A, $id)
        };
    }
    macro_rules! equip {
        ($id:expr) => {{
            let id = $id;
            use_ability(g, r, x, id);
            assert_eq!(host(g), id)
        }};
    }
    match i {
        12042 => assert!(g.obj(enemy!()).tapped),
        12043 => {
            aim!(enemy!());
            other(g, r);
            assert!(g.obj(enemy!()).tapped)
        }
        12050 => {
            r.next(g);
            r.mana(g, host(g));
            assert_eq!(g.player(A).pool.total(), 2)
        }
        12057 => assert_eq!(grave(g, B, "Swamp"), 1),
        12058 | 12062 => assert_eq!(grave(g, B, BS), 1),
        12059 => assert_eq!(body(g, BE), 1),
        12061 | 12167 | 12596 => assert_eq!(grave(g, B, OP), 1),
        12063 => assert_eq!((grave(g, A, BE), grave(g, B, OP)), (1, 1)),
        12064 => {
            assert!(kw(g, x, Keyword::Menace) && kw(g, ally!(), Keyword::Menace));
            other(g, r);
            assert!(!kw(g, x, Keyword::Menace))
        }
        12065 => assert_eq!(grave(g, B, OP), 1),
        12072 | 12073 | 12074 => {
            cast!(HP);
            match i {
                12072 => assert_eq!(my(g), 44),
                12073 => assert_eq!(plus(g, x), 1),
                _ => assert_eq!(my(g), 46),
            }
        }
        12079 => {
            assert_eq!(stat(g, x), (3, 3));
            assert!(kw(g, x, Keyword::Deathtouch));
            kill(g, r, x);
            assert_eq!((grave(g, A, "Plains"), ha(g)), (2, 1))
        }
        12080 => {
            assert_eq!(grave(g, A, "Plains"), 2);
            assert_eq!(stat(g, x), (3, 3));
            assert!(kw(g, x, Keyword::Lifelink))
        }
        12081 => assert!(g.obj(enemy!()).tapped),
        12082 => {
            assert_eq!(tokens(g, "Soldier"), 2);
            assert_eq!(stat(g, tok(g, "Soldier")), (1, 1))
        }
        12097 | 12098 => {
            let id = by(g, FOREST, A);
            aim!(id);
            land(g, r, A);
            assert_eq!(stat(g, id), (3, 3));
            assert!(
                kw(g, id, Keyword::Haste)
                    && kw(
                        g,
                        id,
                        if i == 12097 {
                            Keyword::Trample
                        } else {
                            Keyword::Vigilance
                        }
                    )
            );
            other(g, r);
            assert!(!g.is_creature(id))
        }
        12101 | 12102 | 12240 => {
            let attacker = if i == 12240 {
                equip!(ally!());
                ally!()
            } else {
                x
            };
            if i == 12102 {
                r.next(g);
                aim!(enemy!());
                land(g, r, A)
            }
            aim!(enemy!());
            r.attack(g, A, &[attacker], foe);
            r.until(g, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            assert!(g
                .clone()
                .submit(B, Action::DeclareBlockers { blocks: vec![] })
                .is_err());
            submit(
                g,
                Action::DeclareBlockers {
                    blocks: vec![(enemy!(), attacker)],
                },
            )
        }
        12105 | 12505 | 12506 | 12507 => {
            r.next(g);
            if i == 12505 {
                aim!(enemy!())
            }
            r.attack(g, A, &[x, ally!(), find(g, ME)], foe);
            match i {
                12105 => assert_eq!((stat(g, x), stat(g, ally!())), ((2, 1), (3, 2))),
                12505 => assert!(!g.can_block(enemy!(), x)),
                12506 => assert_eq!(life(g), (43, 37)),
                _ => assert!(kw(g, x, Keyword::FirstStrike)),
            }
        }
        12106 => {
            assert_eq!(ha(g), 2);
            assert!(kw(g, find(g, BA), Keyword::Trample));
            cast!(BA);
            assert_eq!(ha(g), 2)
        }
        12107 => {
            let id = by(g, "Swamp", B);
            assert!(g.characteristics(id).types.has_subtype("Island"));
            assert_eq!(stat(g, x), (2, 2));
            kill(g, r, x);
            assert!(!g.characteristics(id).types.has_subtype("Island"))
        }
        12109 => {
            end(g, r);
            assert!(!kw(g, x, Keyword::Flying));
            r.next(g);
            end(g, r);
            assert!(kw(g, x, Keyword::Flying))
        }
        12110 => {
            cast!("Battlegrowth", obj(x));
            assert_eq!(plus(g, x), 1);
            end(g, r);
            assert_eq!(tokens(g, "Clue"), 1)
        }
        12112 => {
            combat(g, r);
            assert_eq!(stat(g, x), (3, 2));
            assert!(kw(g, x, Keyword::FirstStrike))
        }
        12115 => {
            swing(g, r);
            cast!(HP);
            assert_eq!(my(g), 50)
        }
        12133 => {
            kill(g, r, ally!());
            assert_eq!((hh(g, A, BE), grave(g, A, "Plains")), (1, 1))
        }
        12138 => {
            r.attack(g, A, &[ally!()], foe);
            r.until(g, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            assert!(g
                .clone()
                .submit(B, Action::DeclareBlockers { blocks: vec![] })
                .is_err());
            submit(
                g,
                Action::DeclareBlockers {
                    blocks: vec![(enemy!(), ally!())],
                },
            );
            end(g, r);
            assert_eq!((my(g), ha(g)), (38, 1))
        }
        12152 => {
            swing(g, r);
            end(g, r);
            assert_eq!(grave(g, A, BE), 1)
        }
        12157 => {
            cast!(ME);
            assert_eq!(tokens(g, "Zombie"), 1);
            cast!(BS);
            assert_eq!(tokens(g, "Zombie"), 2);
            assert!(g
                .battlefield
                .iter()
                .any(|&c| g.obj(c).token && plus(g, c) == 1))
        }
        12159 => assert_eq!((grave(g, A, "Plains"), stat(g, host(g))), (2, (0, 2))),
        12162 => {
            hit(g, r);
            assert_eq!(tokens(g, "Clue"), 1)
        }
        12163 | 12258 | 12268 => {
            let id = host(g);
            assert!(g.obj(id).tapped);
            if i == 12163 {
                assert_eq!(tokens(g, "Clue"), 1)
            }
            other(g, r);
            assert!(g.obj(id).tapped)
        }
        12164 => {
            assert!(kw(g, ally!(), Keyword::FirstStrike) && kw(g, ally!(), Keyword::Trample));
            end(g, r);
            assert_eq!(grave(g, A, BE), 1)
        }
        12165 => {
            assert_eq!(ha(g), 1);
            assert!(g.characteristics(host(g)).types.has_subtype("Island"))
        }
        12166 => {
            assert_eq!(host(g), ally!());
            assert_eq!(stat(g, ally!()), (4, 4));
            assert!(kw(g, ally!(), Keyword::Flying) && kw(g, ally!(), Keyword::FirstStrike))
        }
        12168 => assert_eq!(my(g), 50),
        12169 => assert!(g.obj(enemy!()).tapped),
        12170 => {
            assert_eq!(tokens(g, "Zombie"), 8);
            let t = tok(g, "Zombie");
            assert!(kw(g, t, Keyword::Menace));
            assert_eq!(stat(g, t), (2, 2))
        }
        12171 | 12177 => assert_eq!(ha(g), 1),
        12172 => assert_eq!(plus(g, ally!()), 1),
        12173 | 12249 => {
            if i == 12249 {
                kill(g, r, x)
            }
            cast!("Thraben Inspector");
            if i == 12173 {
                aim!(ally!())
            }
            sac!(tok(g, "Clue"));
            if i == 12173 {
                assert_eq!(plus(g, ally!()), 1)
            } else {
                assert_eq!(hh(g, A, n), 1)
            }
        }
        12178 => {
            r.accept = false;
            r.next(g);
            assert!(g.obj(x).tapped)
        }
        12179 => {
            assert_eq!(stat(g, x), (6, 6));
            shoot(g, r, x);
            assert_eq!((grave(g, A, n), tokens(g, "Construct")), (1, 6))
        }
        12180 => {
            assert_eq!(grave(g, B, "Island"), 3);
            other(g, r);
            assert_eq!(grave(g, B, "Island"), 6)
        }
        12181 | 12309 => {
            swing(g, r);
            assert!(!g.obj(x).tapped);
            r.attack(g, A, &[x], foe);
            after(g, r);
            assert_eq!(opp(g), if i == 12181 { 34 } else { 36 })
        }
        12182 => {
            assert!(g.obj(enemy!()).tapped);
            other(g, r);
            assert!(g.obj(enemy!()).tapped)
        }
        12187 | 12189 => {
            let id = by(g, FOREST, A);
            if i == 12187 {
                aim!(id);
                r.attack(g, A, &[x], foe);
                after(g, r);
                assert_eq!(plus(g, id), 3);
                assert_eq!(stat(g, id), (3, 3))
            } else {
                aim!(x);
                land(g, r, A);
                assert_eq!(plus(g, x), 1);
                aim!(id);
                combat(g, r);
                assert_eq!(stat(g, id), (4, 4));
                assert!(kw(g, id, Keyword::Trample))
            }
            assert!(kw(g, id, Keyword::Haste))
        }
        12196 | 12237 => {
            let t = tok(g, "Blood");
            sac!(t);
            assert_eq!(tokens(g, "Blood"), 0);
            if i == 12196 {
                assert_eq!(stat(g, x), (3, 3));
                assert!(kw(g, x, Keyword::Haste))
            } else {
                assert_eq!(body(g, "Blood Artist"), 1);
                assert_eq!(life(g), (41, 39))
            }
        }
        12197 => {
            r.attack(g, B, &[enemy!()], me);
            assert_eq!(plus(g, x), 1)
        }
        12199 => {
            kill(g, r, ally!());
            assert_eq!(host(g), ally!());
            assert_eq!(stat(g, ally!()), (4, 4));
            assert!(g.characteristics(ally!()).types.has_subtype("Zombie"))
        }
        12200 => {
            let id = enemy!();
            r.attack(g, B, &[id], me);
            block(g, r, id, &[x]);
            r.phase(g, B, Step::Main2);
            assert_eq!(ex(g, B, OP), 1);
            kill(g, r, x);
            assert_eq!((body(g, OP), ex(g, B, OP)), (1, 0))
        }
        12201 => {
            cast!(ME);
            assert_eq!(body(g, "Plains"), 6);
            cast!(BE);
            assert_eq!(body(g, "Plains"), 6)
        }
        12205 => {
            aim!(ally!());
            land(g, r, A);
            assert!(g.obj(ally!()).tapped)
        }
        12213 => {
            assert_eq!(ha(g), 1);
            assert!(protected(g, host(g)))
        }
        12217 => {
            assert_eq!(g.player_counter(A, &CounterKind::Named("ENERGY".into())), 2);
            assert_eq!(stat(g, host(g)), (-2, 2))
        }
        12224 => {
            cast!(SH, foe);
            cast!(HP);
            assert_eq!(life(g), (48, 35))
        }
        12225 => {
            blocked!(WALL);
            after(g, r);
            assert!(g.obj(find(g, WALL)).tapped);
            other(g, r);
            assert!(g.obj(find(g, WALL)).tapped)
        }
        12227 => {
            end(g, r);
            assert_eq!(ha(g), 7);
            r.next(g);
            assert_eq!(hb(g), 0)
        }
        12230 => {
            r.next(g);
            cast!(RA);
            r.attack(g, A, &[x], foe);
            assert_eq!(tokens(g, "Soldier"), 4);
            end(g, r);
            assert_eq!(tokens(g, "Soldier"), 2)
        }
        12231 => assert_eq!(hh(g, A, CH), 1),
        12232 => {
            lead(g, r);
            assert_eq!(hh(g, A, "Yoshimaru, Ever Faithful"), 1)
        }
        12233 => {
            cast!("Unsummon", obj(ally!()));
            assert_eq!((grave(g, A, BE), ha(g)), (1, 0))
        }
        12235 => {
            let id = host(g);
            assert!(kw(g, id, Keyword::Haste));
            assert_eq!(g.obj(id).controller, A);
            other(g, r);
            assert_eq!(g.obj(id).controller, B);
            r.next(g);
            assert_eq!(g.obj(id).controller, A)
        }
        12236 => {
            let id = g.player(A).graveyard[0];
            cast!("Raise Dead", obj(id));
            assert_eq!(hh(g, A, BE), 2)
        }
        12238 => {
            assert_eq!(stat(g, x), (5, 5));
            r.next(g);
            assert_eq!(g.player(A).pool.total(), 2)
        }
        12239 => {
            r.next(g);
            assert_eq!(g.player(A).pool.total(), 2)
        }
        12241 => {
            swing(g, r);
            after(g, r);
            assert!(kw(g, x, Keyword::Flying))
        }
        12242 => {
            r.next(g);
            assert_eq!(grave(g, A, n), 1);
            assert!(!g.battlefield.iter().any(|&c| g.is_creature(c)))
        }
        12245 => {
            let t = tok(g, "Goblin");
            assert_eq!(
                stat(g, t),
                if g.obj(x).attached_to == Some(t) {
                    (2, 1)
                } else {
                    (1, 1)
                }
            )
        }
        12246 | 12247 => {
            r.accept = false;
            r.next(g);
            assert_eq!(grave(g, A, n), 1)
        }
        12248 => {
            r.cast(g, B, DS, Some(obj(x)));
            assert_eq!(grave(g, A, BE), 1)
        }
        12250 => {
            assert_eq!(hh(g, A, BE), 1);
            let a = g
                .legal_actions_of_card(A, g.player(A).hand[0])
                .into_iter()
                .find(|a| matches!(a,Action::Cast{choices,..}if choices.alt.is_some()))
                .unwrap();
            submit(g, a);
            r.settle(g);
            assert_eq!((grave(g, A, n), tokens(g, "Eldrazi")), (1, 1))
        }
        12251 => {
            assert_eq!(stat(g, host(g)), (3, 3));
            assert!(kw(g, host(g), Keyword::Lifelink));
            assert_eq!(stat(g, tok(g, "Pilot")), (1, 1))
        }
        12252 => {
            assert_eq!(hh(g, A, BE), 1);
            assert_eq!(stat(g, tok(g, "Illusion")), (3, 3))
        }
        12253 => {
            let id = tok(g, "Dragon");
            assert_eq!(stat(g, id), (4, 4));
            assert!(kw(g, id, Keyword::Flying))
        }
        12261 | 12672 | 12673 => {
            let id = host(g);
            if i == 12673 {
                assert_eq!(stat(g, id), (5, 5))
            }
            r.attack(
                g,
                if i == 12672 { B } else { A },
                &[id],
                if i == 12672 { me } else { foe },
            );
            match i {
                12261 => assert_eq!(opp(g), 38),
                12672 => assert_eq!(opp(g), 37),
                _ => {
                    other(g, r);
                    assert_eq!(grave(g, A, n), 1)
                }
            }
        }
        12262 => {
            r.next(g);
            r.attack(g, A, &[x], obj(find(g, "Jace, Memory Adept")));
            assert_eq!(life(g), (41, 39));
            after(g, r);
            assert_eq!(grave(g, B, "Jace, Memory Adept"), 1)
        }
        12263 => {
            blocked!("White Knight");
            assert!(kw(g, x, Keyword::FirstStrike))
        }
        12270 => {
            r.attack(g, A, &[x], foe);
            let c = ally!();
            assert_eq!(stat(g, c), (1, 1));
            assert!(kw(g, c, Keyword::Flying));
            assert!(g.characteristics(c).types.has_subtype("Spirit"));
            assert_eq!(counter(g, c, CounterKind::Named("FINALITY".into())), 1)
        }
        12273 => {
            assert_eq!(g.obj(find(g, BS)).attached_to, Some(x));
            sac!(find(g, MAP));
            assert_eq!(plus(g, x), 1)
        }
        12274 => assert_eq!(body(g, BE), 1),
        12275 => {
            assert_eq!(hb(g), 0);
            assert_eq!(g.player(B).exile.len(), 3);
            cast!(M, obj(x));
            assert_eq!(hb(g), 3);
            assert!(g.player(B).exile.is_empty())
        }
        12276 => {
            end(g, r);
            assert_eq!(opp(g), 38);
            kill(g, r, host(g));
            assert_eq!(stat(g, tok(g, "Gremlin")), (2, 2))
        }
        12277 => {
            assert!(kw(g, host(g), Keyword::Hexproof));
            cast!(M, obj(host(g)));
            assert_eq!(ha(g), 2)
        }
        12278 => {
            kill(g, r, x);
            assert_eq!(tokens(g, "Mutagen"), 1)
        }
        12279 => {
            cast!(CH);
            assert_eq!(tokens(g, "Clue"), 1)
        }
        12281 => {
            r.attack(g, A, &[ally!()], foe);
            let t = tok(g, "Bear");
            assert_eq!(stat(g, t), (1, 1));
            assert!(kw(g, t, Keyword::Menace) && g.obj(t).tapped);
            end(g, r);
            assert_eq!(opp(g), 37);
            assert!(!g.battlefield.contains(&t))
        }
        12282 => {
            r.attack(g, B, &[find(g, "Savannah Lions")], me);
            r.phase(g, B, Step::Main2);
            assert_eq!(life(g), (39, 39))
        }
        12283 => {
            hit(g, r);
            assert_eq!(ha(g), 2)
        }
        12284 => {
            r.cast(g, B, SH, Some(me));
            assert_eq!(my(g), 40);
            cast!(HP);
            assert_eq!(grave(g, A, n), 1)
        }
        12285 => {
            r.cast(g, B, SH, Some(me));
            assert_eq!(life(g), (38, 39))
        }
        12286 => assert_eq!((stat(g, x), grave(g, B, WING)), ((2, 2), 1)),
        12288 => {
            assert_eq!(
                (grave(g, A, BE), grave(g, B, BE), grave(g, B, BA)),
                (1, 1, 1)
            );
            assert_eq!((body(g, OP), body(g, ME)), (1, 2))
        }
        12289 => {
            equip!(ally!());
            assert_eq!(stat(g, ally!()), (5, 3));
            kill(g, r, ally!());
            assert_eq!(hh(g, A, BE), 1)
        }
        12290 => {
            land(g, r, A);
            land(g, r, A);
            r.next(g);
            assert_eq!(ha(g), 4)
        }
        12293 | 12298 => {
            let c = find(g, CH);
            if i == 12293 {
                r.attack(g, A, &[x, c], foe);
                assert_eq!(stat(g, c), (3, 2))
            } else {
                assert_eq!(plus(g, c), 1);
                r.attack(g, A, &[c], foe);
                assert_eq!(opp(g), 39)
            }
        }
        12306 | 12307 => {
            aim!(enemy!());
            if i == 12306 {
                cast!(CH);
                assert_eq!(stat(g, find(g, CH)), (3, 3))
            } else {
                other(g, r);
                cast!(HP)
            }
            assert!(g.obj(enemy!()).tapped)
        }
        12308 => {
            r.next(g);
            aim!(ally!());
            r.attack(g, A, &[x, ally!()], foe);
            assert!(!g.obj(ally!()).tapped)
        }
        12323..=12334 => {
            assert!(!g.is_face_down(x));
            assert!(g.is_creature(x))
        }
        12362..=12368 => {
            aim!(x);
            if i == 12364 {
                assert_eq!(plus(g, x), 2);
                end(g, r);
                assert_eq!(plus(g, x), 3)
            } else {
                combat(g, r);
                match i {
                    12362 => assert!(kw(g, x, Keyword::Flying)),
                    12363 => assert!(kw(g, x, Keyword::Trample)),
                    12365 => assert_eq!((stat(g, x), stat(g, find(g, ME))), ((4, 3), (2, 1))),
                    12366 => assert!(kw(g, x, Keyword::DoubleStrike)),
                    12367 => assert!(kw(g, x, Keyword::Lifelink)),
                    _ => assert!(
                        kw(g, x, Keyword::Indestructible)
                            && kw(g, find(g, BA), Keyword::Indestructible)
                    ),
                }
            }
        }
        12371 | 12373 => {
            aim!(ally!());
            if i == 12371 {
                kill(g, r, x)
            } else {
                cast!(HP)
            }
            let t = tok(g, "Role");
            assert_eq!(g.obj(t).attached_to, Some(ally!()))
        }
        12397 | 12398 => assert_eq!(stat(g, x), if i == 12397 { (4, 5) } else { (3, 3) }),
        12399 => {
            cast!(HP);
            assert_eq!(plus(g, x), 2)
        }
        12400 => {
            cast!(ME);
            assert_eq!((grave(g, A, n), grave(g, A, ME)), (1, 1))
        }
        12402 | 12404 => {
            r.next(g);
            assert_eq!(my(g), if i == 12402 { 33 } else { 38 });
            if i == 12404 {
                assert!(g.obj(x).tapped)
            }
        }
        12403 => assert_eq!((ha(g), opp(g)), (1, 38)),
        12425 | 12426 | 12428 | 12429 | 12456..=12459 | 12608 | 12609 => {
            r.next(g);
            sac!(x);
            assert!(g.obj(if i >= 12608 { find(g, BA) } else { ally!() }).tapped);
            if i == 12429 {
                aim!(x)
            }
            r.attack(g, A, &[x], foe);
            match i {
                12425 => assert_eq!(stat(g, x), (6, 6)),
                12426 => assert!(!g.obj(x).tapped && plus(g, x) == 1),
                12428 => assert_eq!(tokens(g, "Treasure"), 1),
                12429 => assert_eq!(plus(g, x), 1),
                12456 => {
                    assert_eq!(stat(g, x), (5, 5));
                    assert!(kw(g, x, Keyword::Menace))
                }
                12457 => assert_eq!(body(g, "Plains"), 6),
                12458 => {
                    assert!(kw(g, x, Keyword::FirstStrike));
                    assert_eq!(library(g, A), BE)
                }
                12459 => assert_eq!(stat(g, x), (2, 4)),
                12608 => {
                    assert!(kw(g, x, Keyword::Flying));
                    assert_eq!(stat(g, x), (2, 3))
                }
                _ => assert_eq!(opp(g), 38),
            }
        }
        12430..=12434 => {
            if i == 12430 {
                shoot(g, r, x)
            }
            if i == 12431 {
                kill(g, r, x)
            }
            assert_eq!((grave(g, A, BS), hh(g, A, "Plains")), (1, 1));
            if i == 12433 {
                equip!(ally!());
                assert!(kw(g, ally!(), Keyword::Lifelink));
                assert_eq!(stat(g, ally!()), (3, 3))
            }
        }
        12436..=12439 => {
            assert_eq!(host(g), ally!());
            kill(g, r, ally!());
            assert_eq!(grave(g, A, n), 1);
            cast!("Craw Wurm");
            let c = find(g, "Craw Wurm");
            assert_eq!(g.obj(find(g, n)).attached_to, Some(c));
            match i {
                12436 => {
                    assert!(kw(g, c, Keyword::Trample));
                    assert_eq!(stat(g, c), (7, 5))
                }
                12437 => {
                    assert!(kw(g, c, Keyword::Vigilance));
                    assert_eq!(stat(g, c), (7, 6))
                }
                12438 => {
                    assert!(kw(g, c, Keyword::Fear));
                    assert_eq!(stat(g, c), (7, 4))
                }
                _ => assert!(kw(g, c, Keyword::Flying)),
            }
        }
        12440 | 12441 => {
            swing(g, r);
            assert_eq!(grave(g, A, BE), 1);
            if i == 12440 {
                assert_eq!(stat(g, x), (5, 5))
            } else {
                assert!(kw(g, x, Keyword::Flying))
            }
        }
        12442 => {
            equip!(ally!());
            r.attack(g, A, &[ally!()], foe);
            assert_eq!(stat(g, ally!()), (4, 4));
            assert_eq!(ha(g), 1)
        }
        12444 => {
            r.attack(g, A, &[ally!()], foe);
            let c = enemy!();
            assert!(g.obj(c).tapped);
            assert_eq!(g.obj(c).controller, A);
            end(g, r);
            assert_eq!(opp(g), 36);
            assert_eq!(grave(g, A, n), 1)
        }
        12445 | 12446 | 12447 => {
            if i == 12445 {
                r.attack(g, A, &[ally!()], foe);
                after(g, r);
                assert_eq!((ha(g), my(g)), (1, 39))
            }
            if i == 12446 {
                assert_eq!(hh(g, A, BE), 1)
            }
            kill(g, r, ally!());
            end(g, r);
            match i {
                12445 => assert_eq!(stat(g, tok(g, "Robot")), (2, 2)),
                12446 => assert_eq!(plus(g, x), 1),
                _ => assert_eq!((ha(g), my(g)), (1, 39)),
            }
        }
        12449 => {
            other(g, r);
            assert_eq!(stat(g, tok(g, "Gnome")), (3, 3));
            assert_eq!(stat(g, find(g, ME)), (3, 3))
        }
        12453 => {
            assert_eq!(g.speed(A), 1);
            cast!(SH, foe);
            end(g, r);
            assert_eq!(tokens(g, "Zombie"), 0);
            for _ in 0..2 {
                hit(g, r)
            }
            end(g, r);
            assert_eq!(g.speed(A), 4);
            assert_eq!(tokens(g, "Zombie"), 1)
        }
        12461..=12463 | 12475..=12477 | 12610 | 12611 => {
            match i {
                12461 => {
                    assert!(g.obj(enemy!()).tapped);
                    assert_eq!(counter(g, enemy!(), CounterKind::Named("STUN".into())), 1)
                }
                12462 | 12463 => assert_eq!(tokens(g, "Officer"), if i == 12462 { 2 } else { 3 }),
                12476 => (),
                _ => assert_eq!(grave(g, B, OP), 1),
            }
            assert!(!g.is_creature(x));
            let a=g.legal_actions_of_card(A,x).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.tap.contains(&find(g,"Gigantosaurus"))||choices.cost_picks.iter().flatten().any(|&c|c==find(g,"Gigantosaurus"))));
            if let Some(a) = a {
                submit(g, a);
                r.settle(g)
            } else {
                sac!(x)
            }
            assert!(g.is_creature(x));
            assert!(kw(g, x, Keyword::Flying));
            if i == 12476 {
                swing(g, r);
                assert_eq!(body(g, BA), 1)
            }
        }
        12464..=12467 => {
            match i {
                12464 | 12466 => kill(g, r, x),
                12465 => hit(g, r),
                _ => (),
            };
            let c = *g
                .battlefield
                .iter()
                .find(|&&id| g.is_face_down(id))
                .unwrap();
            assert_eq!(stat(g, c), (2, 2));
            assert_eq!(grave(g, A, "Plains"), 1)
        }
        12468 | 12471 => assert!(kw(g, x, Keyword::Flying)),
        12472 => {
            assert_eq!((grave(g, B, OP), g.obj(x).damage), (1, 2));
            assert_eq!(grave(g, A, "Darksteel Ingot"), 1)
        }
        12473 => {
            assert_eq!(life(g), (43, 37));
            assert_eq!(grave(g, A, "Darksteel Ingot"), 1)
        }
        12474 => {
            assert_eq!(ex(g, B, BS), 1);
            assert_eq!(grave(g, A, "Darksteel Ingot"), 1)
        }
        12490 => {
            assert_eq!(g.monarch(), Some(A));
            kill(g, r, ally!());
            assert_eq!(life(g), (41, 39));
            end(g, r);
            assert_eq!(hh(g, A, BE), 1)
        }
        12491 => {
            assert_eq!(g.monarch(), Some(A));
            r.next(g);
            assert_eq!(stat(g, tok(g, "Dragon")), (5, 5))
        }
        12492 => {
            cast!("Palace Sentinels");
            end(g, r);
            assert_eq!(plus(g, x), 1)
        }
        12494 | 12495 => {
            let c = if i == 12494 { x } else { ally!() };
            aim!(c);
            cast!(CH);
            assert_eq!(g.obj(c).regen_shields, 1);
            kill(g, r, c);
            assert!(g.battlefield.contains(&c) && g.obj(c).tapped);
            assert_eq!(g.obj(c).regen_shields, 0)
        }

        12508..=12510 | 12652 | 12653 => {
            let c = tok(g, "Golem");
            assert_eq!(tokens(g, "Golem"), if i == 12510 { 2 } else { 1 });
            if i == 12509 {
                assert_eq!(stat(g, c), (4, 4))
            } else {
                assert_eq!(stat(g, c), (3, 3));
                assert!(kw(
                    g,
                    c,
                    match i {
                        12508 => Keyword::FirstStrike,
                        12510 => Keyword::Trample,
                        12652 => Keyword::Vigilance,
                        _ => Keyword::Flying,
                    }
                ))
            }
        }
        12511..=12513 => {
            blocked!(WALL);
            after(g, r);
            assert_eq!(grave(g, B, WALL), 1);
            if i == 12512 {
                hit(g, r);
                assert_eq!(ha(g), 3)
            }
        }
        12516 => assert_eq!(plus(g, x) + plus(g, ally!()), 4),
        12517 | 12518 => {
            let q = plus(g, x);
            assert_eq!(q, if i == 12517 { 2 } else { 3 });
            hit(g, r);
            assert_eq!(plus(g, x), q - 1)
        }
        12528 | 12529 => {
            swing(g, r);
            assert_eq!(hb(g), 5)
        }
        12534 => {
            r.next(g);
            assert_eq!(plus(g, x), 1)
        }
        12535 => {
            kill(g, r, x);
            assert_eq!(grave(g, A, n), 1);
            r.next(g);
            assert_ne!(find(g, n), x)
        }
        12536 | 12537 => {
            r.cast(g, B, SH, Some(me));
            r.next(g);
            assert_eq!(g.obj(x).controller, B)
        }
        12540 => {
            let id = host(g);
            assert!(g.obj(id).tapped);
            other(g, r);
            assert!(!g.obj(id).tapped);
            assert_eq!(grave(g, B, BS), 1)
        }
        12580 | 12581 => {
            kill(g, r, ally!());
            end(g, r);
            if i == 12580 {
                assert_eq!(plus(g, x), 1)
            } else {
                assert_eq!(library(g, A), BE)
            }
        }
        12583 => assert_eq!(hh(g, A, ME), 1),
        12584 => {
            equip!(ally!());
            r.attack(g, A, &[ally!()], foe);
            assert_eq!((plus(g, ally!()), plus(g, find(g, ME))), (2, 2))
        }
        12593 => {
            assert_eq!(stat(g, ally!()), (3, 3));
            assert_eq!(stat(g, enemy!()), (3, 3));
            assert_eq!(grave(g, A, BE) + grave(g, A, OP), 0)
        }
        12594 => {
            equip!(ally!());
            r.attack(g, A, &[ally!()], foe);
            after(g, r);
            assert_eq!(tokens(g, "Treasure"), 1)
        }
        12595 => assert_eq!(ha(g), 1),
        12601 => {
            end(g, r);
            assert_eq!((ha(g), my(g), g.speed(A)), (1, 39, 1))
        }
        12602 | 12603 => {
            if i == 12602 {
                assert_eq!(ha(g), 4)
            } else {
                assert_eq!(grave(g, B, OP), 1)
            }
            let permanents = controlled(g, B);
            swing(g, r);
            assert_eq!(controlled(g, B), permanents - 4);
            if i == 12602 {
                kill(g, r, x)
            } else {
                cast!("Diabolic Edict", me)
            }
            assert_eq!(count(g, &g.player(A).library, n), 1);
            assert_eq!(grave(g, A, n), 0)
        }
        12604 => {
            assert_eq!(my(g), 43);
            assert_eq!(grave(g, A, "Darksteel Ingot"), 1);
            assert_eq!(grounds(g), 5)
        }
        12612 | 12613 => {
            if i == 12612 {
                hit(g, r)
            }
            assert_eq!(g.contraption_deck_len(A), 0);
            assert!(matches!(
                g.contraption_sprocket(find(g, "Test Cog")),
                Some(1..=3)
            ))
        }
        12614 | 12615 => {
            blocked!(BA);
            assert_eq!(g.obj(find(g, BA)).damage, 1)
        }
        12616 | 12617 => {
            aim!(enemy!());
            swing(g, r);
            other(g, r);
            assert!(g.must_attack(enemy!()))
        }
        12621 => {
            cast!(HP);
            assert_eq!(my(g), 40);
            cast!(ME);
            assert_eq!(my(g), 39)
        }
        12627 => {
            let c = find(g, "Gigantosaurus");
            assert_eq!(g.obj(c).damage, 4);
            other(g, r);
            assert_eq!(g.obj(c).damage, 4)
        }
        12630 | 12631 => {
            let mut fx = row["fixture"].clone();
            fx["players"][0]["hand"] = json!([n, "Test Mutator"]);
            let h = &mut scenario::build(
                &mut practice::catalog_db(&[
                    "Name:Test Mutator\nManaCost:3 W\nTypes:Creature Cat\nPT:3/4\nK:Mutate:2 W\n",
                ]),
                &serde_json::from_value(fx).unwrap(),
            )
            .unwrap();
            r.cast(h, A, n, None);
            let c = find(h, n);
            let act=h.legal_actions_of_card(A,h.player(A).hand[0]).into_iter().find(|a|matches!(a,Action::Cast{choices,..}if choices.alt==Some(mtg_engine::decision::AltCast::Mutate))).unwrap();
            submit(h, act);
            r.settle(h);
            if i == 12630 {
                assert_eq!(plus(h, c), 1)
            } else {
                assert_eq!(grave(h, B, OP), 1)
            }
        }
        12632 | 12633 => {
            if i == 12632 {
                cast!(ME);
                assert_eq!(stat(g, find(g, ME)), (3, 1));
                assert!(kw(g, find(g, ME), Keyword::Haste))
            } else {
                r.attack(g, A, &[ally!()], foe);
                after(g, r);
                assert_eq!(ha(g), 1)
            }
            kill(g, r, x);
            let c = find(g, n);
            assert_ne!(x, c);
            assert!(!g.is_creature(c));
            assert!(g
                .characteristics(c)
                .types
                .has(mtg_engine::card::CardType::Enchantment))
        }
        12634 | 12635 => {
            r.next(g);
            let c = host(g);
            r.mana(g, c);
            assert_eq!(grave(g, A, FOREST), 1);
            assert_ne!(host(g), c);
            assert_eq!(my(g), if i == 12635 { 39 } else { 40 })
        }
        12636 | 12637 => {
            swing(g, r);
            if i == 12636 {
                assert!(kw(g, x, Keyword::FirstStrike))
            } else {
                assert!(kw(g, x, Keyword::Trample) && kw(g, find(g, BA), Keyword::Trample))
            }
        }
        12640 => {
            cast!(ME);
            assert_eq!(ha(g), 1);
            assert_eq!(controlled(g, A), 16)
        }
        12641 => {
            kill(g, r, ally!());
            assert_eq!(body(g, BA), 1)
        }
        12642 | 12643 => {
            other(g, r);
            assert_eq!(controlled(g, B), 11);
            r.next(g);
            assert_eq!(my(g), 38)
        }
        12654 => {
            shoot(g, r, x);
            assert_eq!(ex(g, A, n), 1);
            let id = g.player(A).exile[0];
            let a = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .expect("recast from exile");
            submit(g, a);
            r.settle(g);
            assert_eq!(body(g, n), 1)
        }
        12661 => {
            assert_eq!(opp(g), 37);
            kill(g, r, x);
            assert_eq!(opp(g), 40)
        }
        12662 | 12663 => {
            let c = if i == 12662 {
                r.next(g);
                x
            } else {
                find(g, CH)
            };
            r.attack(g, A, &[c], foe);
            if i == 12663 {
                assert!(kw(g, c, Keyword::FirstStrike))
            }
            after(g, r);
            assert_eq!(plus(g, c), 1)
        }
        12664 => {
            assert_eq!(minus(g, x), 2);
            kill(g, r, ally!());
            assert_eq!((grave(g, A, "Plains"), minus(g, x)), (1, 1))
        }
        12665 => {
            r.next(g);
            assert_eq!(minus(g, x), 1);
            cast!(BS);
            assert_eq!(minus(g, x), 0)
        }
        12668 | 12669 => {
            if i == 12668 {
                assert_eq!(
                    g.battlefield
                        .iter()
                        .filter(|&&c| g.obj(c).token
                            && g.obj(c).controller == B
                            && g.characteristics(c).types.has_subtype("Goat"))
                        .count(),
                    3
                )
            }
            combat(g, r);
            assert!(g.obj(x).tapped);
            if i == 12668 {
                assert_eq!((ha(g), my(g)), (1, 43))
            } else {
                assert_eq!((plus(g, x), grave(g, B, OP)), (1, 1))
            }
        }
        12676 | 12677 => {
            if i == 12677 {
                kill(g, r, enemy!())
            }
            assert_eq!((ex(g, A, HP), my(g)), (1, 45))
        }

        _ => panic!("missing case {i}"),
    }
}
