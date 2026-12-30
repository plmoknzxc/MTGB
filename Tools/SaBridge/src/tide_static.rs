#[path = "tide_edges.rs"]
mod edges;
use super::*;
use mtg_engine::card::{CounterKind, Keyword};
use mtg_engine::{Step, Zone};
const BEAR: &str = "Runeclaw Bear";
const FOE: &str = "Rumbling Baloth";
const ROCK: &str = "Memnite";
fn idx(r: &Value) -> usize {
    r["seq"].as_u64().unwrap() as usize
}
fn name(r: &Value) -> &str {
    r["name"].as_str().unwrap()
}
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .expect(n)
}
fn count(g: &Game, zone: &[ObjectId], n: &str) -> usize {
    zone.iter().filter(|&&id| g.obj(id).card.name == n).count()
}
fn stats(g: &Game, c: ObjectId) -> (i32, i32) {
    let v = g.card_view(c);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn kw(g: &Game, c: ObjectId, k: Keyword) -> bool {
    g.card_view(c).keywords.contains(&k)
}
fn submit(g: &mut Game, a: Action) {
    g.submit(g.pending().player().unwrap(), a.clone())
        .unwrap_or_else(|e| panic!("{a:?} {e:?}"));
}
fn until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..180 {
        if done(g) {
            return;
        }
        let (_, a) = mtg_engine::scenario::default_answer(g).unwrap();
        submit(g, a)
    }
    panic!("stalled {:?}", g.pending())
}
fn settle(g: &mut Game) {
    until(g, |s| {
        s.stack.is_empty() && matches!(s.pending(), Decision::Priority { .. })
    })
}
pub(super) fn check(mut g: Game, r: &Value) {
    prepare(&mut g, r);
    let src = g.player(A).hand[0];
    let ai = practice::bot(&g, A);
    assert!(
        matches!(ai,Action::Cast{card,..}|Action::PlayLand{card,..} if card==src),
        "AI {} {ai:?}",
        name(r)
    );
    submit(&mut g, ai);
    for _ in 0..120 {
        if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
            return;
        }
        let who = g.pending().player().unwrap();
        let a = if matches!(g.pending(), Decision::Priority { .. }) {
            Action::Pass
        } else {
            practice::bot(&g, who)
        };
        submit(&mut g, a)
    }
    panic!("AI did not finish")
}
pub(super) fn pick(_: &Game, _: &Value, m: &practice::Menu, s: &Selection) -> Option<usize> {
    if s.hand_menu.is_some() {
        return m.choices.iter().position(|c|matches!(&c.answer,Answer::Submit(Action::Cast{choices,..}) if !choices.face_down && choices.alt.is_none() && !choices.bestow));
    }
    None
}

fn main(g: &mut Game, who: PlayerId) {
    until(g, |h| {
        h.active == who
            && h.step == Step::Main1
            && h.stack.is_empty()
            && matches!(h.pending(),Decision::Priority{player}if player==who)
    })
}
fn turn(g: &mut Game) {
    main(g, B);
    main(g, A)
}
fn attack(g: &mut Game, xs: &[ObjectId]) {
    until(g, |h| {
        matches!(h.pending(), Decision::DeclareAttackers { .. })
    });
    submit(
        g,
        Action::DeclareAttackers {
            attackers: xs.iter().map(|&x| (x, Target::Player(B))).collect(),
        },
    );
    settle(g)
}
fn cast(g: &mut Game, n: &str, target: Option<ObjectId>) {
    let who = g.pending().player().unwrap();
    let id = *g
        .player(who)
        .hand
        .iter()
        .find(|&&x| g.obj(x).card.name == n)
        .expect(n);
    submit(
        g,
        Action::cast(id, target.into_iter().map(Target::Object).collect()),
    );
    settle(g)
}

pub(super) fn prepare(g: &mut Game, r: &Value) {
    let i = idx(r);
    if matches!(i, 6307 | 6350 | 6355) {
        let id = find(g, BEAR);
        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
            .counters
            .insert(CounterKind::P1P1, 1);
    }
    if i == 6328 {
        let c = find(g, BEAR);
        g.seat.commanders.push((A, c));
        g.seat.tax.insert(c, 2);
    }
}
pub(super) fn activate(mut g: Game, r: &Value, frames: &mut Vec<Value>, replies: &[Value]) {
    use Keyword::*;
    let i = idx(r);
    if !matches!(i, 6300 | 6310 | 6326 | 6364 | 6365 | 6357 | 6350 | 6355) {
        return;
    }
    let src = g.player(A).hand[0];
    submit(&mut g, Action::cast(src, vec![]));
    settle(&mut g);
    turn(&mut g);
    let id = find(&g, name(r));
    let c = find(&g, BEAR);
    let o = i == 6350 || i == 6355;
    let a=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if o||choices.targets==vec![vec![Target::Object(c)]])).unwrap();
    let a = super::super::stride_tests::tap::replay(&g, r, Zone::Battlefield, a, frames, replies);
    submit(&mut g, a);
    settle(&mut g);
    if o {
        assert!(g.obj(id).tapped && kw(&g, id, if i == 6350 { Reach } else { Deathtouch }));
        return;
    }
    assert_eq!(g.obj(id).attached_to, Some(c));
    let pair = stats(&g, c);
    match i {
        6300 => assert_eq!(pair, (g.player(A).life, g.player(A).life)),
        6310 => assert!(pair == (3, 2) && kw(&g, c, Wither)),
        6326 => {
            let x = 2 + g.player(A).hand.len() as i32;
            assert_eq!(pair, (x, x))
        }
        6357 => assert!(kw(&g, c, Trample) && pair == (6, 2)),
        6364 => assert!(kw(&g, c, FirstStrike) && pair == (4, 2)),
        6365 => assert!(kw(&g, c, Changeling) && pair == (3, 3)),
        _ => unreachable!(),
    }
}
fn tap(g: &mut Game, x: ObjectId) {
    std::sync::Arc::make_mut(&mut g.objects[x.0 as usize]).tapped = true
}
pub(super) fn resolved(g: &Game, r: &Value) {
    use Keyword::*;
    let i = idx(r);
    let id = find(g, name(r));
    assert_eq!(g.obj(id).controller, A);
    let mut h = g.clone();
    let bear = || find(g, BEAR);
    let foe = || find(g, FOE);
    let host = || g.obj(id).attached_to.unwrap();
    let source = |k| assert!(kw(g, id, k));
    let elf = || find(g, "Llanowar Elves");
    let crow = || find(g, "Storm Crow");
    match i {
        6298 => {
            turn(&mut h);
            cast(&mut h, "Furor of the Bitten", Some(bear()));
            assert_eq!(stats(&h, bear()), (6, 6))
        }
        6299 => assert!(kw(g, host(), Vigilance) && stats(g, host()) == (4, 4)),
        6300 | 6310 | 6326 | 6357 | 6364 | 6365 => assert!(g.obj(id).attached_to.is_none()),
        6301 => {
            assert!(kw(g, host(), Hexproof));
            edges::blockers(&mut h, host(), false)
        }
        6302 => assert_eq!(g.obj(id).counters.get(&CounterKind::P1P1), Some(&4)),
        6303 | 6311 | 6370 => assert!(g.damage_would_be_prevented(
            if i == 6303 { find(g, ROCK) } else { foe() },
            Target::Object(id),
            true
        )),
        6304 => assert!(kw(g, host(), Vigilance) && stats(g, host()) == (4, 4)),
        6305 => {
            turn(&mut h);
            attack(&mut h, &[id]);
            assert_eq!(h.battlefield.iter().filter(|&&c| h.obj(c).token).count(), 2)
        }
        6306 => assert_eq!(stats(g, id), (3, 3)),
        6307 => {
            turn(&mut h);
            for x in [id, bear()] {
                let mut test = h.clone();
                until(&mut test, |s| {
                    matches!(s.pending(), Decision::DeclareAttackers { .. })
                });
                submit(
                    &mut test,
                    Action::DeclareAttackers {
                        attackers: vec![(x, Target::Player(B))],
                    },
                );
                until(&mut test, |s| {
                    matches!(s.pending(), Decision::DeclareBlockers { .. })
                });
                assert!(test
                    .submit(
                        B,
                        Action::DeclareBlockers {
                            blocks: vec![(elf(), x), (foe(), x)]
                        }
                    )
                    .is_err());
                submit(
                    &mut test,
                    Action::DeclareBlockers {
                        blocks: vec![(foe(), x)],
                    },
                );
            }
        }
        6308 => assert_eq!(stats(g, id), (4, 4)),
        6309 | 6315 | 6336 => {
            use mtg_engine::card::seat::{StickerKind, StickerSpec};
            let k = match i {
                6309 => Trample,
                6315 => Flying,
                _ => Vigilance,
            };
            assert!(!kw(g, id, k.clone()));
            h.seat.stickers.insert(
                id,
                vec![mtg_engine::seat::sticker::AppliedSticker {
                    owner: A,
                    sheet_idx: 0,
                    entry_idx: 0,
                    spec: StickerSpec {
                        kind: StickerKind::Art,
                        word: None,
                        tickets: 0,
                        text: "art".into(),
                        pt: None,
                        keywords: vec![],
                        activated: vec![],
                        mana_abilities: vec![],
                        triggers: vec![],
                        statics: vec![],
                    },
                }],
            );
            h.refresh();
            assert!(kw(&h, id, k))
        }
        6312 => {
            let c = host();
            assert!(
                g.obj(c).controller == A
                    && stats(g, c) == (1, 1)
                    && kw(g, c, Deathtouch)
                    && g.characteristics(c).types.has_subtype("Assassin")
            )
        }
        6313 | 6341 => {
            tap(&mut h, host());
            main(&mut h, B);
            assert!(h.obj(host()).tapped)
        }
        6314 | 6354 | 6345 => {
            let c = if i == 6345 { elf() } else { foe() };
            tap(&mut h, c);
            tap(&mut h, bear());
            turn(&mut h);
            assert!(h.obj(c).tapped && !h.obj(bear()).tapped)
        }
        6316 | 6327 => assert_eq!(stats(g, id), (2, 2)),
        6317 => assert_eq!(stats(g, id), (2, 1)),
        6318 => assert!(!g.can_block(find(g, "Ornithopter"), crow())),
        6319 | 6332 => {
            turn(&mut h);
            assert_eq!(h.attack_candidates().contains(&id), i == 6319)
        }
        6320 | 6325 => assert!(g
            .card_view(if i == 6320 { bear() } else { id })
            .keywords
            .iter()
            .any(|k| matches!(k, Protection(_) | ProtectionFrom(..)))),
        6321 => assert!(
            stats(g, host()) == (1, 1)
                && g.characteristics(host()).types.has_subtype("Skeleton")
                && g.obj(host()).controller == B
        ),
        6322 => {
            turn(&mut h);
            let p = stats(&h, id).0;
            attack(&mut h, &[id]);
            assert_eq!(stats(&h, id).0, p + 3)
        }
        6323 => {
            assert!(g.obj(id).tapped);
            source(Menace)
        }
        6324 => {
            turn(&mut h);
            cast(&mut h, "Raise the Alarm", None);
            let c = *h.battlefield.iter().find(|&&x| h.obj(x).token).unwrap();
            assert!(h.damage_would_be_prevented(id, Target::Object(c), true))
        }
        6328 | 6368 => {
            turn(&mut h);
            let c = h.player(A).hand[0];
            assert!(h.check_action(A, &Action::cast(c, vec![])).is_ok());
            submit(&mut h, Action::cast(c, vec![]));
            assert_eq!(
                h.battlefield.iter().filter(|&&x| h.obj(x).tapped).count(),
                if i == 6328 { 1 } else { 2 }
            )
        }
        6329 | 6363 => {
            main(&mut h, B);
            cast(&mut h, ROCK, None);
            assert!(h.obj(find(&h, ROCK)).tapped)
        }
        6330 | 6371 => assert!(g.must_attack(host()) && stats(g, host()) == (4, 4)),
        6331 => {
            source(Vigilance);
            source(Trample);
            assert_eq!(stats(g, id), (4, 4))
        }
        6333 => {
            assert_eq!(stats(g, bear()), (4, 2));
            main(&mut h, B);
            assert_eq!(stats(&h, bear()), (2, 4))
        }
        6334 => {
            turn(&mut h);
            attack(&mut h, &[id]);
            main(&mut h, B);
            assert!(kw(&h, id, Menace))
        }
        6335 => {
            source(Trample);
            assert!(g
                .card_view(id)
                .keywords
                .iter()
                .any(|k| format!("{k:?}").contains("Rampage")));
            edges::blockers(&mut h, id, true)
        }
        6337 => {
            turn(&mut h);
            attack(&mut h, &[id]);
            main(&mut h, B);
            assert_eq!(h.player(B).life, 39)
        }
        6338 => assert!(kw(g, bear(), Haste) && g.must_attack(bear())),
        6339 => assert!(g.characteristics(bear()).types.has_subtype("Sliver")),
        6340 => assert!(kw(g, host(), FirstStrike) && stats(g, host()) == (3, 2)),
        6342 => assert!(kw(g, host(), FirstStrike) && stats(g, host()) == (6, 6)),
        6343 => assert_eq!(stats(g, bear()), (2, 4)),
        6344 => {
            assert_eq!(stats(g, bear()), (3, 3));
            tap(&mut h, id);
            h.refresh();
            assert_eq!(stats(&h, bear()), (2, 2))
        }
        6346 => {
            turn(&mut h);
            assert_eq!(stats(&h, bear()), (3, 3))
        }
        6347 => {
            turn(&mut h);
            cast(&mut h, "Bonesplitter", None);
            main(&mut h, B);
            until(&mut h, |s| {
                matches!(s.pending(), Decision::Priority { player: A })
            });
            assert!(h
                .legal_actions_of_card(A, find(&h, "Bonesplitter"))
                .iter()
                .any(|a| matches!(a, Action::Activate { .. })))
        }
        6348 => assert_eq!(stats(g, id), (4, 6)),
        6349 => assert_eq!(stats(g, find(g, "Swamp")), (1, 1)),
        6350 | 6355 => assert!(kw(g, bear(), if i == 6350 { Reach } else { Deathtouch })),
        6351 => {
            let c = find(g, "Phantom Warrior");
            assert!(kw(g, c, Hexproof) && stats(g, c) == (3, 3))
        }
        6352 => assert_eq!(stats(g, bear()), (2, 3)),
        6353 | 6360 => assert!(
            !g.attack_candidates().contains(&bear()) && g.attack_candidates().contains(&crow())
        ),
        6356 => {
            turn(&mut h);
            assert!(h.can_block(foe(), id));
            cast(&mut h, "Abzan Runemark", Some(id));
            assert!(!h.can_block(foe(), id))
        }
        6358 => {
            attack(&mut h, &[bear()]);
            assert_eq!(stats(&h, bear()), (3, 2))
        }
        6359 => {
            let n = "Isamaru, Hound of Konda";
            for _ in 0..2 {
                turn(&mut h);
                cast(&mut h, n, None)
            }
            assert_eq!(count(&h, &h.battlefield, n), 2)
        }
        6361 => assert!(g.cant_block(find(g, "Black Knight"))),
        6362 => {
            assert!(kw(g, bear(), Haste));
            assert_eq!(stats(g, find(g, "Isamaru, Hound of Konda")), (3, 2))
        }
        6366 => assert!(!g.can_block(find(g, "Ornithopter"), id) && g.can_block(foe(), id)),
        6367 => assert_eq!(stats(g, id), (2, 2)),
        6369 => {
            assert_eq!(stats(g, id), (2, 2));
            edges::duelist(&mut h, id)
        }
        6372 => assert_eq!(stats(g, bear()), (3, 2)),
        _ => unreachable!(),
    }
}
