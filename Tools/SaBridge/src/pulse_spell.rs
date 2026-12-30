//! Real spell casts with independently checked AI and client choices.
use super::*;
use mtg_engine::card::{CounterKind, Keyword};
use mtg_engine::Step;
const BEAR: &str = "Runeclaw Bear";
const FOE: &str = "Rumbling Baloth";
const ROCK: &str = "Memnite";
const FLY: &str = "Wind Drake";
fn name(r: &Value) -> &str {
    r["name"].as_str().unwrap()
}
fn find(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .expect(n)
}
fn count(g: &Game, z: &[ObjectId], n: &str) -> usize {
    z.iter().filter(|&&id| g.obj(id).card.name == n).count()
}
fn stats(g: &Game, id: ObjectId) -> (i32, i32) {
    let v = g.card_view(id);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn kw(g: &Game, id: ObjectId, k: Keyword) -> bool {
    g.card_view(id).keywords.contains(&k)
}
fn submit(g: &mut Game, a: Action) {
    g.submit(g.pending().player().unwrap(), a.clone())
        .unwrap_or_else(|e| panic!("{a:?} {e:?}"));
}
fn until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..250 {
        if done(g) {
            return;
        }
        let (_, a) = mtg_engine::scenario::default_answer(g).unwrap();
        submit(g, a);
    }
    panic!("stalled {:?}", g.pending())
}
fn settled(s: &Game) -> bool {
    s.stack.is_empty()
        && s.cast_window().is_none()
        && matches!(s.pending(), Decision::Priority { .. })
}
fn settle(g: &mut Game) {
    until(g, settled)
}
fn next(g: &Game) -> Game {
    let mut h = g.clone();
    until(&mut h, |s| {
        s.turn > g.turn && s.step == Step::Main1 && settled(s)
    });
    h
}

pub(super) fn check(mut g: Game, r: &Value) {
    prepare(&mut g, r);
    let id = g.player(A).hand[0];

    let ai = practice::bot(&g, A);
    assert!(
        matches!(ai,Action::Cast{card,..}if card==id),
        "AI {} {ai:?}",
        name(r)
    );
    if matches!(i(r), 10868 | 10872 | 10910 | 10913 | 10951) {
        let Action::Cast { choices, .. } = &ai else {
            unreachable!()
        };
        assert!(
            !choices.targets[0].is_empty(),
            "AI selected an empty damage allocation"
        );
        assert!(choices.targets[0].iter().all(|target| match target {
            Target::Object(id) => g.obj(*id).controller == B,
            Target::Player(id) => *id == B,
        }));
    }
    submit(&mut g, ai);
    for _ in 0..160 {
        if settled(&g) {
            assert!(!g.player(A).hand.contains(&id));
            return;
        }
        if let Decision::GameOver { winners } = g.pending() {
            assert_eq!(i(r), 10928);
            assert_eq!(winners, vec![A]);
            assert!(g.player(B).library.is_empty());
            return;
        }
        let who = g.pending().player().unwrap();
        let a = if g.cast_window().is_none() && matches!(g.pending(), Decision::Priority { .. }) {
            Action::Pass
        } else {
            practice::bot(&g, who)
        };
        submit(&mut g, a)
    }
    panic!("AI stalled {:?}", g.pending());
}

fn i(r: &Value) -> usize {
    r["seq"].as_u64().unwrap() as usize
}

const ZOM: &str = "Walking Corpse";

const SWORD: &str = "Short Sword";
const ANG: &str = "Glorious Anthem";
const AIR: &str = "Air Elemental";
const SNOW: &str = "Snow-Covered Forest";
const CHANGE: &str = "Changeling Outcast";
const LEG: &str = "Isamaru, Hound of Konda";
pub(super) fn prepare(g: &mut Game, r: &Value) {
    let k = i(r);
    let edit = |g: &mut Game, n: &str| find(g, n).0 as usize;
    for name in match k {
        10871 | 10876 | 10877 | 10882 => vec![BEAR, FLY],
        10963 => vec![FOE],
        10994 => vec![BEAR],
        10821 | 10851 | 10854 => vec!["Forest", "Island"],
        _ => vec![],
    } {
        let idx = edit(g, name);
        std::sync::Arc::make_mut(&mut g.objects[idx]).tapped = true;
    }
    if matches!(k, 10950 | 10990) {
        let idx = edit(g, FOE);
        std::sync::Arc::make_mut(&mut g.objects[idx])
            .counters
            .insert(CounterKind::P1P1, 3);
    }
    if matches!(k, 10828 | 10929) {
        let mut db = practice::catalog_db(&[]);
        g.create_card(
            if k == 10828 { A } else { B },
            db.get("Holy Strength").unwrap(),
            mtg_engine::Zone::Battlefield,
        );
    }
    if k == 10929 {
        let target = find(g, FOE);
        let idx = edit(g, "Holy Strength");
        std::sync::Arc::make_mut(&mut g.objects[idx]).attached_to = Some(target);
    }
    if matches!(k, 10828 | 10886 | 10903 | 10929 | 10972) {
        let idx = edit(g, if k == 10828 { "Holy Strength" } else { SWORD });
        let target = find(
            g,
            match k {
                10828 => BEAR,
                10903 => AIR,
                _ => FOE,
            },
        );
        std::sync::Arc::make_mut(&mut g.objects[idx]).attached_to = Some(target);
    }
    g.refresh();
    match k {
        10840 | 10850 | 10886 | 10913 | 10935 | 10994 => {
            let attacker = find(g, if k == 10840 { BEAR } else { FOE });
            let mut attackers = vec![(attacker, Target::Player(if k == 10840 { B } else { A }))];
            if k == 10840 {
                attackers.push((find(g, ZOM), Target::Player(B)))
            }
            until(g, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            submit(g, Action::DeclareAttackers { attackers });
            if k == 10840 {
                until(g, |s| {
                    matches!(s.pending(), Decision::DeclareBlockers { .. })
                });
                let blocks = vec![(find(g, FOE), attacker), (find(g, ROCK), find(g, ZOM))];
                submit(g, Action::DeclareBlockers { blocks });
            }
            until(g, |s| settled(s) && s.pending().player() == Some(A));
        }
        10854 => submit(g, Action::Pass),
        10857 => {
            g.dev(mtg_engine::DevOp::Mana {
                player: B,
                colors: vec![2],
                amount: 3,
            })
            .unwrap();
            assert_eq!(g.player(B).pool.counts()[2], 3);
        }
        10905 => until(g, |s| s.step == Step::End && settled(s)),
        10884 | 10892 | 10924 => {
            let t = if k == 10884 {
                Target::Player(B)
            } else {
                Target::Object(find(g, BEAR))
            };
            submit(g, Action::cast(g.player(A).hand[1], vec![t]));
            settle(g)
        }
        _ => (),
    }
}
pub(super) fn activate(mut g: Game, r: &Value, _: &mut Vec<Value>, _: &[Value]) {
    let id = g.player(A).hand[0];
    match i(r) {
        10856 | 10864 | 10963 => {
            // Creatures entering after this spell resolves must still participate.
            let provoke = i(r) == 10963;
            let target = find(&g, if provoke { FOE } else { BEAR });
            if provoke {
                // On the opponent's turn their creature can untap and attack.
                // The blocking requirement must expire before our next turn.
                let mut opp = next(&g);
                opp.dev(mtg_engine::DevOp::Tap {
                    card: target,
                    tapped: true,
                })
                .unwrap();
                submit(&mut opp, Action::Pass);
                submit(&mut opp, Action::cast(id, vec![Target::Object(target)]));
                settle(&mut opp);
                assert!(!opp.obj(target).tapped);
                assert_eq!(opp.player(A).hand.len(), 1);
                let mut attacking = opp.clone();
                until(&mut attacking, |s| {
                    matches!(s.pending(), Decision::DeclareAttackers { .. })
                });
                submit(
                    &mut attacking,
                    Action::DeclareAttackers {
                        attackers: vec![(target, Target::Player(A))],
                    },
                );
                let mut following = next(&opp);
                let attack = find(&following, BEAR);
                until(&mut following, |s| {
                    matches!(s.pending(), Decision::DeclareAttackers { .. })
                });
                submit(
                    &mut following,
                    Action::DeclareAttackers {
                        attackers: vec![(attack, Target::Player(B))],
                    },
                );
                until(&mut following, |s| {
                    matches!(s.pending(), Decision::DeclareBlockers { .. })
                });
                submit(&mut following, Action::DeclareBlockers { blocks: vec![] });
            }

            submit(&mut g, Action::cast(id, vec![Target::Object(target)]));
            settle(&mut g);
            let mut db = practice::catalog_db(&[]);
            g.dev(mtg_engine::DevOp::Put {
                owner: if provoke { A } else { B },
                def: db.get("Raging Goblin").unwrap(),
                zone: mtg_engine::Zone::Battlefield,
                count: 1,
                ready: true,
                bottom: false,
            })
            .unwrap();
            let late = find(&g, "Raging Goblin");
            let atk = if provoke { late } else { target };
            until(&mut g, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            submit(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(atk, Target::Player(B))],
                },
            );
            until(&mut g, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            let mut blocks = if provoke {
                vec![]
            } else {
                vec![(find(&g, FOE), atk)]
            };
            assert!(g
                .clone()
                .submit(
                    B,
                    Action::DeclareBlockers {
                        blocks: blocks.clone()
                    }
                )
                .is_err());
            blocks.push((if provoke { target } else { late }, atk));
            submit(&mut g, Action::DeclareBlockers { blocks });
        }
        10852 => {
            g.dev(mtg_engine::DevOp::Life {
                player: B,
                life: 10,
            })
            .unwrap();
            submit(&mut g, Action::cast(id, vec![Target::Player(B)]));
            until(&mut g, |s| matches!(s.pending(), Decision::GameOver { .. }));
            assert!(matches!(g.pending(),Decision::GameOver{winners}if winners==vec![A]));
            assert_eq!(g.player(B).life, 0);
        }
        10861 | 10983 => {
            let tgts = if i(r) == 10861 {
                vec![Target::Player(A)]
            } else {
                vec![]
            };
            submit(&mut g, Action::cast(id, tgts));
            let mut decliners = vec![];
            for _ in 0..20 {
                if settled(&g) {
                    break;
                }
                if let Decision::PickOptions { player, .. } = g.pending() {
                    decliners.push(player);
                    submit(&mut g, Action::PickOptions { picks: vec![1] })
                } else {
                    submit(&mut g, Action::Pass)
                }
            }
            assert_eq!(decliners, vec![A, B]);
            assert_eq!((g.player(A).life, g.player(B).life), (40, 40));
            if i(r) == 10861 {
                assert_eq!(g.player(A).hand.len(), 3)
            } else {
                assert_eq!(count(&g, &g.player(B).graveyard, FOE), 1)
            }
        }
        10868 | 10872 | 10913 | 10951 => {
            // CR 107.1c allows no targets. CR 601.2d requires at least one
            // point per target once a nonempty group has been chosen.
            let k = i(r);
            let mut empty = Action::cast(id, vec![]);
            let x = if k == 10872 { 0 } else { 2 };
            if let Action::Cast { choices, .. } = &mut empty {
                choices.x = x;
                choices.targets = vec![vec![]];
            }
            assert!(g.legal_actions_of_card(A,id).iter().any(|act| matches!(act, Action::Cast{choices,..} if choices.x==x&&choices.targets==vec![vec![]])));
            let mut invalid = empty.clone();
            if let Action::Cast { choices, .. } = &mut invalid {
                choices.x = 0;
                choices.targets = vec![vec![Target::Object(find(&g, FOE))]];
                match k {
                    10951 => choices.targets[0].push(Target::Player(B)),
                    10872 => choices.targets[0].push(Target::Player(B)), // only creatures
                    _ => (),
                }
            }
            assert!(g.check_action(A, &invalid).is_err());
            submit(&mut g, empty);
            assert!(!matches!(g.pending(), Decision::Allocate { .. }));
            settle(&mut g);
            assert_eq!(
                (
                    g.player(A).life,
                    g.player(B).life,
                    g.obj(find(&g, FOE)).damage
                ),
                (40, 40, 0)
            );
            assert_eq!(count(&g, &g.player(A).graveyard, name(r)), 1);
        }
        10936 => {
            let victim = find(&g, FOE);
            let mut cast = Action::cast(id, vec![Target::Object(victim)]);
            if let Action::Cast { choices, .. } = &mut cast {
                choices.x = 4;
            }
            submit(&mut g, cast);
            settle(&mut g);
            assert_eq!(
                (g.player(A).life, count(&g, &g.player(B).graveyard, FOE)),
                (44, 1)
            );
        }
        10869 | 10898 => {
            let mut cast = Action::cast(id, vec![]);
            if let Action::Cast { choices, .. } = &mut cast {
                choices.targets = vec![vec![Target::Object(find(&g, FOE))]; 2]
            }
            assert!(g.check_action(A, &cast).is_err());
        }
        _ => (),
    }
}
pub(super) fn pick(g: &Game, r: &Value, m: &practice::Menu, s: &Selection) -> Option<usize> {
    let k = i(r);
    let pos = |key: &str| m.choices.iter().position(|c| c.key == key);
    let group = s
        .cast_path
        .as_ref()
        .map_or(usize::from(s.first_target.is_some()), |p| p.groups.len());
    let size = match k {
        10826 | 10995 => 6,
        10851 | 10818 | 10825 | 10830 | 10836 | 10837 | 10849 | 10868 | 10871 | 10872 | 10876
        | 10877 | 10882 | 10897 | 10902 | 10910 | 10915 | 10918 | 10930 | 10932 | 10934 | 10942
        | 10961 | 10967 => 2,
        10901 if group == 0 => 2,
        _ => 1,
    };
    if s.hand_menu.is_some() {
        return pos("choice:0");
    }
    if m.choices.iter().any(|c| c.label.starts_with("X =")) {
        let x = match k {
            10847 | 10868 | 10913 | 10977 => 3,
            10969 => 1,
            _ => 2,
        };
        return pos(&format!("choice:{x}"));
    }
    if let Some(p) = &s.cast_path {
        if p.current.len() >= size && m.kind == "InputSelectTargets" && pos("ok").is_some() {
            return pos("ok");
        }
    }
    if matches!(k, 10878 | 10899 | 10908 | 10947 | 10987)
        && matches!(
            g.pending(),
            Decision::PickOptions {
                purpose: mtg_engine::decision::Purpose::ChooseDestination,
                ..
            }
        )
    {
        assert_eq!(
            m.choices
                .iter()
                .map(|c| c.label.as_str())
                .collect::<Vec<_>>(),
            vec!["置于牌库顶", "置于牌库底"]
        );
        return pos(if k % 2 == 0 { "choice:0" } else { "choice:1" });
    }
    if k == 10932 && pos("choice:1").is_some() {
        return pos("choice:1");
    }
    if k == 10990 && pos("choice:2").is_some() {
        return pos("choice:2");
    }
    if matches!(k, 10821 | 10843 | 10861 | 10880 | 10901 | 10928 | 10940) {
        if let Some(j) = pos("player:1") {
            return Some(j);
        }
    } else if !matches!(k, 10990) {
        if let Some(j) = pos("player:2") {
            return Some(j);
        }
    }
    let target = match k {
        10828 | 10833 | 10842 | 10845 | 10856 | 10864 | 10867 | 10870 | 10871 | 10876 | 10877
        | 10882 | 10921 | 10925 | 10930 | 10941 | 10962 | 10971 => BEAR,
        10898 if group == 1 => BEAR,
        10897 | 10915 | 10918 if s.cast_path.as_ref().is_some_and(|p| !p.current.is_empty()) => FLY,
        10869 | 10916 | 10957 | 10959 | 10986 | 10989 if group == 0 => BEAR,
        10825 | 10948 => SNOW,
        10837 | 10839 | 10889 | 10912 | 10984 => FLY,
        10903 | 10931 => AIR,
        10904 | 10922 | 10873 => ANG,
        10907 | 10939 | 10972 | 10997 | 10860 => SWORD,
        10917 | 10974 => "Field of Ruin",
        10927 => "Forest",
        10952 | 10970 => CHANGE,
        10955 | 10958 => LEG,
        10973 => "Shinka, the Bloodsoaked Keep",
        10895 => "Bloodrock Cyclops",
        10966 => "Darksteel Myr",
        10960 => BEAR,
        _ => FOE,
    };
    if !s.cards.is_empty() || !s.new_targets.is_empty() {
        if s.cards.len() + s.new_targets.len() >= size {
            if let Some(j) = pos("ok").or_else(|| pos("confirm-cards")) {
                return Some(j);
            }
        }
        return m.choices.iter().position(|c| match c.answer {
            Answer::Toggle(id) => !s.cards.contains(&id),
            Answer::PickNewTarget(t) => !s.new_targets.contains(&t),
            _ => false,
        });
    }
    if let Some(j) = g
        .battlefield
        .iter()
        .rev()
        .chain(&g.player(A).graveyard)
        .filter(|&&id| g.obj(id).card.name == target)
        .find_map(|id| pos(&format!("card:{}", id.0 + 1)))
    {
        return Some(j);
    }
    pos("yes")
}
fn forced_block(g: &Game) {
    let mut h = g.clone();
    let attacker = find(g, BEAR);
    let blocker = find(g, FOE);
    until(&mut h, |s| {
        matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    submit(
        &mut h,
        Action::DeclareAttackers {
            attackers: vec![(attacker, Target::Player(B))],
        },
    );
    until(&mut h, |s| {
        matches!(s.pending(), Decision::DeclareBlockers { .. })
    });
    assert!(h
        .clone()
        .submit(B, Action::DeclareBlockers { blocks: vec![] })
        .is_err());
    submit(
        &mut h,
        Action::DeclareBlockers {
            blocks: vec![(blocker, attacker)],
        },
    );
}
fn granted(g: &Game, k: usize) {
    let mut h = g.clone();
    let actor = find(g, BEAR);
    let target = if matches!(k, 10944 | 10945) {
        Target::Player(B)
    } else {
        Target::Object(find(g, FOE))
    };
    let act = g
        .legal_actions_of_card(A, actor)
        .into_iter()
        .find(|a| matches!(a,Action::Activate{choices,..}if choices.targets==vec![vec![target]]))
        .unwrap();
    submit(&mut h, act);
    settle(&mut h);
    assert!(h.obj(actor).tapped);
    match k {
        10866 => assert!(h.obj(find(g, FOE)).tapped),
        10944 | 10945 => assert_eq!(h.player(B).life, 39),
        10925 | 10971 => assert_eq!(count(&h, &h.player(B).hand, FOE), 1),
        _ => unreachable!(),
    }
    assert!(next(g).activated_of(actor).is_empty());
}
fn granted_mana(g: &Game, k: usize) {
    let mut h = g.clone();
    let land = *g
        .battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == "Forest" && !g.obj(id).tapped)
        .unwrap();
    let black = mtg_engine::mana::Color::B;
    let index = g
        .mana_abilities_of(land)
        .iter()
        .position(|a| match &a.produce {
            mtg_engine::card::ManaProduce::AnyColor => k == 10887,
            mtg_engine::card::ManaProduce::Color(c) => *c == black && k == 10859,
            _ => false,
        })
        .unwrap();
    submit(
        &mut h,
        Action::ActivateMana {
            source: land,
            index,
            color: (k == 10887).then_some(black),
        },
    );
    assert_eq!(h.player(A).pool.counts()[2], 1);
    assert_eq!(h.battlefield.contains(&land), k == 10887);
}
pub(super) fn resolved(g: &Game, r: &Value) {
    use mtg_engine::mana::Color;
    use Keyword::*;
    let a = g.player(A);
    let b = g.player(B);
    let hand = |n| count(g, &a.hand, n);
    let bh = |n| count(g, &b.hand, n);
    let ours = |n| count(g, &a.graveyard, n);
    let foe = |n| count(g, &b.graveyard, n);
    let field = |n| count(g, &g.battlefield, n);
    let ex = |n| count(g, &b.exile, n);
    let obj = |n| g.obj(find(g, n));
    let pt = |n| stats(g, find(g, n));
    let has = |n, k| kw(g, find(g, n), k);
    let sub = |n, t: &str| g.characteristics(find(g, n)).types.has_subtype(t);
    let color = |n| g.characteristics(find(g, n)).colors.clone();
    let plus = |n| {
        obj(n)
            .counters
            .get(&CounterKind::P1P1)
            .copied()
            .unwrap_or(0)
    };
    let dmg = |n| obj(n).damage;
    let tapped = |n| obj(n).tapped;
    let h = a.hand.len();
    let life = (a.life, b.life);
    let k = i(r);
    assert_eq!(ours(name(r)), 1);
    match k {
        10818 => assert_eq!((foe(ROCK), foe("Tidehollow Strix")), (1, 1)),
        10819 => {
            assert_eq!(pt(FOE), (2, 2));
            assert_eq!(stats(&next(g), find(g, FOE)), (2, 2))
        }
        10820 => assert!(color(FOE).is_empty()),
        10821 | 10854 => assert!(g
            .battlefield
            .iter()
            .filter(|&&id| g.obj(id).controller == A)
            .all(|&id| !g.obj(id).tapped)),
        10822 | 10831 => {
            let yes = if k == 10822 { BEAR } else { ROCK };
            for key in [Hexproof, Indestructible] {
                assert!(has(yes, key.clone()) && !has(FOE, key.clone()));
                assert_eq!(has(BEAR, key.clone()), k == 10822);
                assert!(!kw(&next(g), find(g, yes), key))
            }
        }
        10823 => assert_eq!((b.exile.len(), b.hand.len(), b.graveyard.len()), (5, 0, 0)),
        10824 | 10873 => assert_eq!(foe(ANG), 2),
        10825 => assert_eq!(foe(SNOW), 2),
        10826 => {
            for n in [FOE, BEAR, FLY, ZOM, ROCK, "Fugitive Wizard"] {
                assert_eq!(bh(n), 1)
            }
        }
        10827 | 10858 => assert_eq!(color(FOE), vec![Color::R]),
        10828 => assert_eq!((foe(FOE), field(BEAR), field("Holy Strength")), (1, 1, 1)),
        10829 | 10885 => {
            let returned = |p| {
                g.battlefield
                    .iter()
                    .filter(|&&o| g.obj(o).controller == p && g.obj(o).tapped)
                    .count()
            };
            assert_eq!(ours(ROCK), 1);
            for n in ["Forest", "Island"] {
                assert_eq!(field(n), 3);
                assert_eq!(ours(n), 0)
            }
            assert_eq!(returned(A), if k == 10829 { 6 } else { 4 });
            assert_eq!(returned(B), usize::from(k == 10885));
        }
        10830 | 10901 | 10918 => {
            assert!(tapped(FOE) && tapped(FLY));
            assert_eq!(h, usize::from(k == 10901));
            assert_eq!(a.life, if k == 10918 { 38 } else { 40 })
        }
        10832 => {
            for p in [a, b] {
                assert_eq!(g.obj(*p.library.last().unwrap()).card.name, ANG)
            }
        }
        10833 => assert_eq!((foe(FOE), field(BEAR)), (1, 1)),
        10834 | 10976 => {
            for &id in &g.battlefield {
                let v = g.characteristics(id);
                if !v.types.has(mtg_engine::card::CardType::Land) {
                    continue;
                }
                assert_eq!(stats(g, id), (2, 2));
                if k == 10976 {
                    assert!(v.types.has_subtype("Elemental"));
                    for key in [Reach, Haste, Indestructible] {
                        assert!(kw(g, id, key))
                    }
                }
            }
            assert!(g.is_creature(find(g, "Forest")) && g.is_creature(find(g, "Plains")));
        }
        10835 => assert_eq!(dmg(FOE), 1),
        10836 => assert_eq!((b.life, foe(FOE)), (36, 1)),
        10837 => {
            for n in [FLY, ZOM] {
                assert_eq!(color(n), vec![Color::G])
            }
        }
        10838 => assert_eq!(a.life, 44),
        10839 => assert_eq!(color(FLY), vec![Color::G]),
        10840 => assert_eq!((foe(ROCK), dmg(FOE)), (1, 1)),
        10841 => assert_eq!(pt(FOE), (0, 1)),
        10842 => assert_eq!(h, 2),
        10843 => assert_eq!(life, (46, 40)),
        10844 => assert_eq!(obj(FOE).regen_shields, 1),
        10845 => assert_eq!((obj(BEAR).regen_shields, obj(FOE).regen_shields), (1, 0)),
        10846 | 10853 => assert_eq!(color(FOE), vec![Color::B]),
        10847 => assert_eq!((pt(BEAR), pt(FOE)), ((3, 3), (4, 4))),
        10848 => assert_eq!((bh(FOE), field(FOE)), (1, 0)),
        10849 => assert_eq!((foe(FOE), foe(FLY), h), (1, 1, 2)),
        10850 | 10874 => assert_eq!(ex(FOE), 1),
        10851 => assert_eq!(
            (
                bh(FOE),
                g.battlefield.iter().filter(|&&o| g.obj(o).tapped).count()
            ),
            (1, 2)
        ),
        10852 => assert_eq!(life, (40, 40)),
        10855 | 10956 => assert_eq!(foe(FOE), 2),
        10856 | 10864 | 10869 | 10963 => {
            if k == 10963 {
                assert_eq!(h, 1);
                assert!(!tapped(FOE))
            }
            forced_block(g)
        }
        10857 => {
            assert_eq!(b.pool.counts(), [0; 6]);
            assert!(g
                .battlefield
                .iter()
                .filter(|&&o| g.obj(o).controller == B)
                .all(|&o| g.obj(o).tapped))
        }
        10859 | 10887 => granted_mana(g, k),
        10860 => assert_eq!(foe(SWORD), 2),
        10861 => assert_eq!((h, a.life), (0, 35)),
        10862 => assert_eq!(color(FOE), vec![Color::W]),
        10863 => assert_eq!((dmg("Serra Angel"), b.life), (2, 38)),
        10865 => assert_eq!(color(FOE), vec![Color::U]),
        10866 | 10925 | 10944 | 10945 | 10971 => granted(g, k),
        10867 => assert_eq!(obj(BEAR).controller, B),
        10868 => assert_eq!((b.life, dmg(FOE)), (38, 1)),
        10870 | 10879 => {
            let (n, expected) = if k == 10870 {
                (BEAR, (4, 4))
            } else {
                (FOE, (2, 2))
            };
            assert_eq!(field(n), 2);
            for &id in &g.battlefield {
                if g.obj(id).card.name == n {
                    assert_eq!(stats(g, id), expected)
                }
            }
        }
        10871 | 10876 | 10877 | 10882 => {
            for n in [BEAR, FLY] {
                assert!(!tapped(n));
                assert_eq!(pt(n), if k == 10871 { (3, 3) } else { (4, 4) })
            }
        }
        10872 => assert_eq!((dmg(FOE), foe(FLY)), (3, 1)),
        10875 => assert_eq!((dmg(FOE), foe(BEAR)), (2, 1)),
        10878 | 10899 | 10908 | 10947 | 10987 => {
            let lib = &a.library;
            assert_eq!(lib.len(), 21);
            let end = if k % 2 == 0 { lib.last() } else { lib.first() };
            assert_eq!(g.obj(*end.unwrap()).card.name, FOE);
        }
        10880 => assert_eq!(h, 5),
        10881 => assert_eq!((pt(BEAR), has(BEAR, Changeling)), ((4, 2), true)),
        10883 => assert_eq!(life, (38, 38)),
        10884 => assert_eq!(life, (40, 36)),
        10886 => assert_eq!((ex(SWORD), ex(FOE)), (1, 1)),
        10888 => {
            assert_eq!(h, 1);
            for t in ["Island", "Forest", "Swamp", "Mountain", "Plains"] {
                assert!(sub("Forest", t))
            }
        }
        10889 => assert_eq!((foe(FLY), a.life), (1, 41)),
        10890 | 10911 | 10923 | 10988 => assert_eq!(foe(FOE), 1),
        10891 => assert_eq!((field(FOE), foe(BEAR)), (1, 1)),
        10892 => assert_eq!((a.life, foe(BEAR)), (48, 1)),
        10893 => assert_eq!(life, (45, 35)),
        10894 => {
            assert_eq!(color(FOE), vec![Color::B]);
            assert!(sub("Forest", "Swamp") && !sub("Forest", "Forest"))
        }
        10895 => assert_eq!(foe("Bloodrock Cyclops"), 1),
        10896 => assert_eq!(h, 3),
        10897 | 10915 => assert_eq!((ours(BEAR), ours(ROCK), foe(FOE), foe(FLY)), (1, 1, 1, 1)),
        10898 => {
            assert_eq!(g.card_view(find(g, FOE)).name, BEAR);
            assert_eq!((pt(FOE), pt(BEAR)), ((2, 2), (2, 2)))
        }
        10900 | 10902 => assert_eq!(bh(FOE), 2),

        10903 => assert_eq!((foe(AIR), foe(SWORD)), (1, 1)),
        10904 => assert_eq!((foe(ANG), a.life), (1, 43)),
        10905 => assert_eq!((a.life, h), (38, 2)),
        10906 => assert_eq!(h, 3),
        10907 => assert_eq!((foe(SWORD), a.life), (1, 41)),
        10909 => assert_eq!((foe(BEAR), b.life, field(FOE)), (1, 36, 1)),
        10910 => assert_eq!((foe(FOE), foe(FLY)), (1, 1)),
        10912 => assert_eq!((foe(FLY), a.life), (1, 43)),
        10913 => assert_eq!(dmg(FOE), 3),
        10914 => assert_eq!(life, (44, 36)),
        10916 => assert_eq!((b.life, field(BEAR)), (38, 1)),
        10917 | 10974 => assert_eq!((foe("Field of Ruin"), b.life), (1, 38)),
        10919 => assert_eq!(hand(BEAR), 2),
        10920 => assert_eq!(
            (tapped(ZOM), ours(ROCK), foe("Fugitive Wizard")),
            (true, 1, 1)
        ),
        10921 => {
            assert!(has(BEAR, Landwalk("Forest".into())) && !has(FOE, Landwalk("Forest".into())))
        }
        10922 => assert_eq!((foe(ANG), foe("Honor of the Pure")), (1, 1)),
        10924 => assert_eq!((obj(BEAR).controller, obj(BEAR).owner, foe(ZOM)), (A, B, 1)),
        10926 => assert_eq!(life, (38, 35)),
        10927 => assert_eq!((foe("Forest"), ours("Forest"), field("Forest")), (2, 3, 0)),
        10928 => assert_eq!(h, 4),
        10929 => assert_eq!((foe(SWORD), foe("Holy Strength"), pt(FOE)), (1, 1, (4, 4))),
        10930 => assert_eq!((plus(BEAR), plus(FLY), plus(FOE)), (1, 1, 0)),
        10931 => assert_eq!((dmg(AIR), has(AIR, Flying)), (2, false)),
        10932 => assert_eq!((hand(BEAR), hand(FLY)), (1, 1)),
        10933 => assert_eq!((ours(BEAR), h), (1, 2)),
        10934 | 10938 => assert_eq!((foe(FLY), dmg(FOE)), (1, 2)),
        10935 => assert_eq!((a.life, dmg(FOE), dmg(BEAR)), (39, 2, 1)),
        10936 => assert_eq!(life, (42, 38)),
        10937 => assert_eq!(h, 3),
        10939 => assert_eq!(g.obj(b.library[b.library.len() - 4]).card.name, SWORD),
        10940 => assert_eq!((foe(FOE), plus(BEAR)), (1, 1)),
        10941 => {
            assert_eq!((h, pt(BEAR), has(BEAR, Flying)), (1, (4, 4), true));
            assert!(
                sub(BEAR, "Angel")
                    && g.characteristics(find(g, BEAR))
                        .types
                        .has(mtg_engine::card::CardType::Artifact)
            );
        }
        10942 => assert_eq!(
            (tapped(FOE), tapped(AIR), dmg(FOE), dmg(AIR)),
            (true, true, 0, 2)
        ),
        10943 => assert_eq!((b.life, dmg(FOE)), (37, 1)),
        10946 => assert_eq!((a.life, foe(BEAR), field(FOE)), (38, 1, 1)),
        10948 => assert_eq!((foe(SNOW), b.life), (1, 39)),
        10949 => assert_eq!((pt(ZOM), pt(BEAR)), ((4, 3), (3, 3))),
        10950 => assert_eq!((plus(FOE), plus(BEAR)), (0, 3)),
        10951 => assert_eq!(b.life, 37),
        10952 => assert_eq!((pt(CHANGE), has(CHANGE, Trample)), ((5, 5), true)),
        10953 => assert_eq!((dmg(FOE), dmg(FLY), dmg(ZOM)), (2, 1, 0)),
        10954 => assert_eq!((foe(FOE), b.graveyard.len(), b.library.len()), (1, 5, 11)),
        10955 => assert_eq!((pt(LEG), has(LEG, Trample)), ((5, 4), true)),
        10957 => assert_eq!((ours(BEAR), dmg(FOE)), (1, 2)),
        10958 => assert_eq!((pt(LEG), has(LEG, Lifelink)), ((4, 3), true)),
        10959 | 10986 | 10989 => assert_eq!((dmg(BEAR), dmg(FOE)), (0, 2)),
        10960 => assert_eq!(foe(BEAR), 1),
        10961 => assert_eq!((field(CHANGE), field("Avian Changeling")), (1, 1)),
        10962 => assert_eq!(pt(BEAR), (8, 2)),
        10964 => assert_eq!((tapped(FOE), foe(BEAR)), (true, 1)),
        10965 => assert_eq!((foe(FOE), b.life), (1, 39)),
        10966 => assert_eq!(foe("Darksteel Myr"), 1),
        10967 => assert_eq!((foe(FOE) + foe(FLY), field(FOE) + field(FLY)), (1, 1)),
        10968 => assert_eq!((b.hand.len(), b.life), (6, 37)),
        10969 => {
            assert_eq!(pt(FOE), (2, 2));
            for p in [A, B] {
                assert_eq!(g.player_counter(p, &CounterKind::Named("RAD".into())), 1)
            }
        }
        10970 => assert_eq!((pt(CHANGE), has(CHANGE, FirstStrike)), ((3, 3), true)),
        10972 => assert_eq!((foe(SWORD), dmg(FOE)), (1, 2)),
        10973 => assert_eq!((foe("Shinka, the Bloodsoaked Keep"), foe("Forest")), (1, 1)),
        10975 => assert_eq!((foe(FOE), field(FOE), h), (1, 1, 1)),
        10977 => assert_eq!((foe(BEAR), foe("Darksteel Myr"), field(FOE)), (1, 1, 1)),
        10978 => assert_eq!((tapped(FOE), b.life), (true, 36)),
        10979 => assert_eq!(h, 2),
        10980 => assert_eq!((h, a.life), (2, 42)),
        10981 => assert_eq!((b.life, dmg(FOE)), (38, 1)),
        10982 => assert_eq!((foe("Darksteel Myr"), ours(BEAR)), (1, 1)),
        10983 => assert_eq!((field(FOE), a.life), (1, 34)),
        10984 => {
            assert_eq!(
                (pt(FLY), color(FLY), has(FLY, Flying)),
                ((1, 1), vec![Color::U], false)
            );
            assert!(sub(FLY, "Frog"));
        }
        10985 => {
            for n in [ROCK, "Tidehollow Strix"] {
                assert!(has(n, Haste));
                assert!(!kw(&next(g), find(g, n), Haste))
            }
        }
        10990 => assert_eq!(plus(FOE), 1),
        10991 => assert_eq!((pt("Ovalchase Dragster"), pt(BEAR)), ((8, 1), (4, 2))),
        10992 => assert_eq!((pt(BEAR), pt(ZOM)), ((3, 3), (3, 2))),
        10993 => assert_eq!((hand("Eldrazi Devastator"), a.exile.len()), (1, 0)),
        10994 => assert!(!tapped(BEAR) && tapped(FOE)),
        10995 => {
            for n in [BEAR, FOE, FLY, ZOM, ROCK, "Tidehollow Strix"] {
                assert_eq!(
                    g.battlefield
                        .iter()
                        .filter(|&&id| g.obj(id).controller == A && g.obj(id).card.name == n)
                        .count(),
                    1
                )
            }
        }
        10996 => assert_eq!(
            (
                field("Prowling Nightstalker"),
                ours(ROCK),
                ours("Swamp"),
                field("Swamp")
            ),
            (1, 1, 2, 0)
        ),
        10997 => assert_eq!((foe(SWORD), b.life), (1, 41)),
        _ => panic!("unreviewed spell {k}"),
    }
}
