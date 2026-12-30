//! Independent effect assertions for the first Pick 2 sample and sibling scripts.
use super::*;
use mtg_engine::decision::Purpose;

const SMALL: &str = "Limited Goblin";
const PING: &str = "Limited Damage";
const LARGE: &str = "Limited Large";

fn scene(
    db: &mut CardDb,
    own: Vec<&str>,
    opp: Vec<&str>,
    hand: Vec<&str>,
    other: Vec<&str>,
    top: &str,
    life: i32,
    actor: PlayerId,
) -> Game {
    let mut board = own;
    for land in ["Forest", "Plains", "Swamp", "Island", "Mountain"] {
        board.extend([land, land]);
    }
    scenario::build(
        db,
        &serde_json::from_value(json!({
            "name":"Limited", "players":[
                {"life":life,"battlefield":board,"hand":hand,"library":vec![top;12]},
                {"battlefield":opp,"hand":other,"library":vec!["Forest";12]}],
            "start":{"turn":4,"active":actor.0,"phase":"main1"}
        }))
        .unwrap(),
    )
    .unwrap()
}

fn cast(g: &mut Game, who: PlayerId, targets: Vec<Target>) {
    let id = g.player(who).hand[0];
    g.submit(who, Action::cast(id, targets)).unwrap();
    resolve(g);
}

fn discard(db: &mut CardDb, p: &Printing) {
    let hand = vec![
        "Forest",
        "Mana Confluence",
        SMALL,
        RELIC,
        "Module Walker",
        "Module Spirit4",
        PING,
        "Isamaru, Hound of Konda",
    ];
    let expected: &[usize] = match p.name {
        "Coercion" => &[0, 1, 2, 3, 4, 5, 6, 7],
        "Divest" => &[2, 3, 5, 7],
        "Encroach" => &[1],
        "Inquisition of Kozilek" => &[2, 3, 4, 6, 7],
        "Psychic Spear" => &[5],
        "Despise" => &[2, 4, 5, 7],
        "Duress" => &[3, 4, 6],
        "Ostracize" => &[2, 5, 7],
        "Shattered Dreams" => &[3],
        "Lay Bare the Heart" => &[2, 3, 4, 5, 6],
        "Distress" | "Dark Inquiry" | "Pilfer" | "Thoughtseize" => &[2, 3, 4, 5, 6, 7],
        _ => panic!("unreviewed hand filter"),
    };
    let mut g = scene(
        db,
        vec![],
        vec![],
        vec![p.name],
        hand.clone(),
        "Forest",
        20,
        A,
    );
    let ours = Action::cast(g.player(A).hand[0], vec![Target::Player(A)]);
    assert_eq!(
        g.check_action(A, &ours).is_ok(),
        p.script.contains("ValidTgts$ Player")
    );
    cast(&mut g, A, vec![Target::Player(B)]);
    let Decision::PickCards {
        player: A,
        purpose: Purpose::Discard,
        options,
        min: 1,
        max: 1,
        ..
    } = g.pending()
    else {
        panic!("{:?}", g.pending())
    };
    assert_eq!(options.len(), expected.len());
    for (i, &id) in g.player(B).hand.iter().enumerate() {
        assert_eq!(options.contains(&id), expected.contains(&i), "{}", hand[i]);
        let mut t = g.clone();
        let result = t.submit(A, Action::PickCards { cards: vec![id] });
        if !expected.contains(&i) {
            assert!(result.is_err());
            continue;
        }
        result.unwrap();
        assert_eq!(t.player(B).hand.len(), hand.len() - 1);
        assert_eq!(t.obj(t.player(B).graveyard[0]).moved_from, Some(id));
        assert_eq!(
            t.player(A).life,
            if p.name == "Thoughtseize" { 18 } else { 20 }
        );
    }
}

pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    let k = p.chain.unwrap().target;
    if k == "HandPick" {
        return discard(db, p);
    }
    if k == "CatchUp" {
        for life in [18, 20, 22] {
            for behind in [false, true] {
                let mut g = scene(
                    db,
                    vec![],
                    if behind { vec![BEAR] } else { vec![] },
                    vec![p.name],
                    vec![],
                    "Forest",
                    life,
                    A,
                );
                cast(&mut g, A, vec![]);
                assert_eq!(g.player(A).life, if life < 20 { life + 6 } else { life });
                let tokens: Vec<_> = g
                    .battlefield
                    .iter()
                    .filter(|&&id| g.obj(id).token)
                    .collect();
                assert_eq!(tokens.len(), if behind { 3 } else { 0 });
                for &id in tokens {
                    assert_eq!(
                        (
                            g.obj(id).controller,
                            g.card_view(id).power,
                            g.card_view(id).toughness
                        ),
                        (A, Some(1), Some(1))
                    );
                }
            }
        }
        return;
    }
    if k == "Satchel" {
        for top in [SMALL, RELIC, "Forest"] {
            let mut g = scene(db, vec![p.name], vec![], vec![], vec![], top, 20, A);
            let src = find(&g, p.name, A);
            let a = g
                .legal_actions_of_card(A, src)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            g.submit(A, a).unwrap();
            assert!(g.obj(src).tapped);
            resolve(&mut g);
            assert_eq!(g.player(A).life, if top == RELIC { 22 } else { 20 });
            assert_eq!(
                g.player(A).library.len(),
                if top == "Forest" { 11 } else { 12 }
            );
            assert_eq!(
                g.battlefield.iter().filter(|&&id| g.obj(id).token).count(),
                usize::from(top == SMALL)
            );
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&id| g.obj(id).card.name == "Forest")
                    .count(),
                if top == "Forest" { 3 } else { 2 }
            );
        }
        return;
    }
    if k == "Prevent" {
        for actor in [A, B] {
            for face in [false, true] {
                let mut g = scene(
                    db,
                    vec![p.name, BEAR],
                    vec![],
                    vec![PING],
                    vec![PING],
                    "Forest",
                    20,
                    actor,
                );
                let body = find(&g, BEAR, A);
                cast(
                    &mut g,
                    actor,
                    vec![if face {
                        Target::Player(A)
                    } else {
                        Target::Object(body)
                    }],
                );
                let stopped = if face {
                    actor == A && p.name == "Personal Sanctuary"
                } else {
                    p.name == "Mark of Asylum" || actor == A && p.name == "Light of Sanction"
                };
                assert_eq!(
                    if face {
                        20 - g.player(A).life
                    } else {
                        g.card_view(body).damage
                    },
                    if stopped { 0 } else { 2 }
                );
            }
        }
        return;
    }
    let mut board = vec![SMALL, LARGE];
    let mut opp = vec![BEAR, SMALL];
    if k == "Tunneler" {
        board.push(p.name)
    }
    if k == "DamageMill" {
        opp.push(p.name)
    }
    let spell = if k == "DamageMill" { PING } else { p.name };
    let mut g = scene(
        db,
        board,
        opp,
        vec![spell, KILL, KILL],
        vec![],
        "Forest",
        20,
        A,
    );
    let small = find(&g, SMALL, A);
    let big = find(&g, LARGE, A);
    let other = find(&g, BEAR, B);
    let target = Target::Object(small);
    let src = g.player(A).hand[0];
    match k {
        "Freeze" | "FreezeTwo" => {
            let targets = [Target::Object(other), Target::Object(find(&g, SMALL, B))];
            for count in 0..=2 {
                let mut t = g.clone();
                let mut a = Action::cast(src, targets[..count].to_vec());
                if count == 0 {
                    if let Action::Cast { choices, .. } = &mut a {
                        choices.targets = vec![vec![]];
                    }
                }
                if k == "Freeze" && count != 1 {
                    assert!(t.check_action(A, &a).is_err());
                    continue;
                }
                t.submit(A, a).unwrap();
                resolve(&mut t);
                for turn in [4, 5, 7] {
                    advance(&mut t, |x| x.turn == turn && x.step == Step::Main1);
                    for (i, id) in [other, find(&t, SMALL, B)].into_iter().enumerate() {
                        assert_eq!(t.obj(id).tapped, i < count && turn < 7);
                    }
                }
            }
        }
        "Tunneler" | "Bypass" => {
            assert!(g.can_block(other, small));
            if k == "Tunneler" {
                let id = find(&g, p.name, A);
                let mut chosen = None;
                for a in g.legal_actions_of_card(A, id) {
                    if let Action::Activate { ref choices, .. } = a {
                        assert!(!choices
                            .targets
                            .iter()
                            .flatten()
                            .any(|t| *t == Target::Object(big)));
                        if choices.targets == vec![vec![target]] {
                            chosen = Some(a);
                        }
                    }
                }
                g.submit(A, chosen.unwrap()).unwrap();
                assert!(g.obj(id).tapped);
                resolve(&mut g);
            } else {
                cast(&mut g, A, vec![target]);
            }
            assert!(!g.can_block(other, small));
            assert!(g.can_block(other, big));
            advance(&mut g, |t| t.turn == 5 && t.step == Step::Main1);
            assert!(g.can_block(other, small));
        }
        "DamageMill" => {
            let id = find(&g, p.name, B);
            cast(&mut g, A, vec![Target::Object(id)]);
            assert_eq!(g.card_view(id).damage, 2);
            resolve(&mut g);
            assert_eq!(
                (g.player(A).library.len(), g.player(B).library.len()),
                (10, 12)
            );
        }
        "Throw" => {
            for id in [small, big, other] {
                let mut t = g.clone();
                let mut a = Action::cast(src, vec![Target::Player(B)]);
                assert!(t.check_action(A, &a).is_err());
                let Action::Cast { choices, .. } = &mut a else {
                    unreachable!()
                };
                choices.cost_picks = vec![vec![id]];
                let result = t.submit(A, a);
                if id == other || id == big && p.name == "Goblin Grenade" {
                    assert!(result.is_err());
                    continue;
                }
                result.unwrap();
                assert!(!t.battlefield.contains(&id));
                resolve(&mut t);
                assert_eq!(
                    t.player(B).life,
                    if p.name == "Goblin Grenade" {
                        15
                    } else if id == small {
                        18
                    } else {
                        16
                    }
                );
            }
        }
        "Ring" | "Angel" => {
            cast(&mut g, A, vec![]);
            let id = find(&g, p.name, A);
            let Decision::PickTargets {
                player: A, options, ..
            } = g.pending()
            else {
                panic!("{:?}", g.pending())
            };
            assert!(!options.contains(&Target::Object(id)));
            assert_eq!(
                options.contains(&Target::Object(find(&g, "Forest", A))),
                k == "Angel"
            );
            g.submit(
                A,
                Action::PickTargets {
                    targets: vec![Target::Object(other)],
                },
            )
            .unwrap();
            resolve(&mut g);
            if k == "Angel" {
                let mut t = g.clone();
                cast(&mut t, A, vec![Target::Object(other)]);
                assert!(t.battlefield.contains(&other));
            } else {
                assert_eq!(g.player(B).exile.len(), 1);
            }
            cast(&mut g, A, vec![Target::Object(id)]);
            if k == "Angel" {
                cast(&mut g, A, vec![Target::Object(other)]);
                assert!(!g.battlefield.contains(&other));
            } else {
                resolve(&mut g);
                assert!(g.player(B).exile.is_empty());
                assert_ne!(find(&g, BEAR, B), other);
            }
        }
        "RegenAura" => {
            cast(&mut g, A, vec![target]);
            assert_eq!(g.card_view(small).power, Some(4));
            assert_eq!(
                g.card_view(small).toughness,
                Some(if p.name == "Molting Snakeskin" { 2 } else { 4 })
            );
            let a = g
                .legal_actions_of_card(A, small)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            g.submit(A, a).unwrap();
            resolve(&mut g);
            cast(&mut g, A, vec![target]);
            assert!(g.battlefield.contains(&small) && g.obj(small).tapped);
            cast(&mut g, A, vec![target]);
            assert!(!g.battlefield.contains(&small));
        }
        "Shield" => {
            cast(&mut g, A, vec![target]);
            let Decision::PickOptions {
                player: A,
                purpose: Purpose::ProtectionColor,
                options,
                ..
            } = g.pending()
            else {
                panic!()
            };
            assert_eq!(options.len(), 5);
            for idx in 0..5 {
                let mut t = g.clone();
                t.submit(A, Action::PickOptions { picks: vec![idx] })
                    .unwrap();
                assert_ne!(g.card_view(small).keywords, t.card_view(small).keywords);
                advance(&mut t, |s| s.turn == 5 && s.step == Step::Main1);
                assert_eq!(g.card_view(small).keywords, t.card_view(small).keywords);
            }
        }
        "Web" => {
            for host in [small, big] {
                let mut t = g.clone();
                cast(&mut t, A, vec![Target::Object(host)]);
                assert!(t.cant_block(host));
                advance(&mut t, |s| {
                    matches!(s.pending(), Decision::DeclareAttackers { .. })
                });
                assert!(!t.attack_candidates().contains(&host));
                advance(&mut t, |s| !s.stack.is_empty() || s.turn == 5);
                if host == big {
                    resolve(&mut t);
                }
                assert_eq!(t.cant_block(host), host == small);
            }
        }
        _ => panic!("unknown pick 2 family {k}"),
    }
}
