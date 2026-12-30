use super::*;
use mtg_engine::{CardDb, ObjectId, Step};

const B: PlayerId = PlayerId(1);

fn next(g: &mut Game) {
    let (who, act) = scenario::default_answer(g).unwrap();
    g.submit(who, act).unwrap();
}

fn until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..100 {
        if done(g) {
            return;
        }
        assert!(g.stack.is_empty(), "unexpected stack");
        next(g);
    }
    panic!("no expected event")
}

fn activate(g: &Game, id: ObjectId) -> Option<Action> {
    g.legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| matches!(a, Action::Activate { .. }))
}

fn cast(g: &mut Game, who: PlayerId, target: Option<ObjectId>) {
    let id = g.player(who).hand[0];
    g.submit(
        who,
        Action::cast(id, target.map(Target::Object).into_iter().collect()),
    )
    .unwrap();
}

fn validate(g: &mut Game, p: &Printing, count: usize) {
    let kind = p.chain.unwrap().target;
    let mut all = tokens(g);
    assert_eq!(
        all.len(),
        count + usize::from(kind == "duodrone"),
        "{}",
        p.name
    );
    if kind == "duodrone" {
        all.sort_by_key(|&id| u8::from(g.obj(id).controller == B));
    }
    for (i, id) in all.into_iter().enumerate() {
        let who = if kind == "wanted" || (kind == "duodrone" && i == 1) {
            B
        } else {
            A
        };
        let o = g.obj(id);
        assert_eq!((o.owner, o.controller), (who, who));
        assert_eq!(o.tapped, kind == "draw_two");
        assert!(o.card.types.has(CardType::Artifact) && !g.is_creature(id));
        let label = &p.token.unwrap().script.lines().next().unwrap()[5..];
        assert_eq!(o.card.name, label);
        if label == "Food Token" {
            let mut branch = g.clone();
            let life = branch.player(A).life;
            let a = activate(&branch, id).unwrap();
            branch.submit(A, a).unwrap();
            assert!(!branch.battlefield.contains(&id));
            assert_eq!(branch.player(A).life, life);
            resolve(&mut branch);
            assert_eq!(branch.player(A).life, life + 3);
        } else {
            assert_eq!(label, "Treasure Token");
            let mut branch = g.clone();
            if o.tapped {
                assert!(branch.legal_mana_actions(who, &|s| s == id).is_empty());
                until(&mut branch, |g| !g.obj(id).tapped);
            }
            if matches!(branch.pending(), Decision::Priority { player } if player != who) {
                pass(&mut branch);
            }
            let mana = branch.legal_mana_actions(who, &|s| s == id);
            assert_eq!(mana.len(), 5, "{} {:?}",p.name,branch.pending());
            for act in mana {
                let mut test = branch.clone();
                test.submit(who, act).unwrap();
                assert!(!test.battlefield.contains(&id));
                assert_eq!(test.stack.len(), branch.stack.len());
            }
        }
    }
}

#[path = "token_powerstone.rs"]
mod powerstone;

#[path = "token_artifact_action.rs"]
mod artifact_action;

#[path = "token_flashback.rs"]
mod flashback;

pub fn verify(db: &mut CardDb, p: &Printing) {
    if p.chain.unwrap().target == "flashback" {
        return flashback::verify(db, p, |g,p| validate(g, p, p.chain.unwrap().ops[0].1 as usize));
    }
    if p.chain.unwrap().target.starts_with("action_") {
        return artifact_action::verify(db, p);
    }
    if p.token.unwrap().key == "c_a_powerstone_mana" {
        return powerstone::verify(db, p);
    }
    let c = p.chain.unwrap();
    let kind = c.target;
    let mut field = vec![p.name, "Forest", "Forest"];
    let mut other = vec!["Island", "Island"];
    let mut hand = vec![];
    let mut grave = vec![];
    match kind {
        "grave" => {
            field.remove(0);
            grave.push(p.name);
        }
        "vault" => grave.push("Memnite"),
        "oven" | "trader" => field.push("Memnite"),
        "mahadi" | "descend" | "morbid" | "other" | "wanted" => {
            hand.push("Trial Break");
            field.push("Memnite");
            other.push("Ornithopter");
        }
        "artisan" => hand.extend(["Trial Mark"; 2]),
        "draw_two" => hand.extend(["Trial Cantrip"; 3]),
        "dockside" => {
            field = vec!["Mountain", "Forest", "Memnite"];
            hand.push(p.name);
            other.extend(["Ornithopter", "Trial Aura"]);
        }
        "bounty" => {
            field = vec!["Mountain"; 7];
            hand.push(p.name);
        }
        _ => {}
    }
    let build = |db: &mut CardDb, field: &[&str], other: &[&str], grave: &[&str]| {
        scenario::build(db,&serde_json::from_value(json!({"name":p.name,"players":[
            {"hand":hand,"battlefield":field,"graveyard":grave,"library":vec!["Island";12]},
            {"hand":["Memnite","Memnite","Memnite"],"battlefield":other,"library":vec!["Island";12]}],
            "start":{"active":0,"turn":4,"phase":"main1"}})).unwrap()).unwrap()
    };
    let mut g = build(db, &field, &other, &grave);
    let src = if kind == "grave" {
        g.player(A).graveyard[0]
    } else {
        g.battlefield[0]
    };
    let expected = c.ops[0].1 as usize;
    match kind {
        "dockside" | "bounty" => {
            if kind == "dockside" {
                let mut zero = build(db, &field, &other[..2], &grave);
                cast(&mut zero, A, None);
                resolve(&mut zero);
                resolve(&mut zero);
                assert!(tokens(&zero).is_empty());
            }
            cast(&mut g, A, None);
            if kind == "dockside" {
                resolve(&mut g);
            }
        }
        "other" | "mahadi" | "morbid" | "descend" | "wanted" => {
            if kind == "morbid" {
                assert!(activate(&g, src).is_none());
            }
            if matches!(kind, "other" | "descend" | "mahadi") {
                let mut alt = g.clone();
                cast(&mut alt, A, g.battlefield.last().copied());
                resolve(&mut alt);
                if kind != "other" {
                    until(&mut alt, |s| !s.stack.is_empty() || s.active == B);
                }
                if kind == "mahadi" {
                    resolve(&mut alt);
                    assert_eq!(tokens(&alt).len(), 1);
                } else {
                    assert!(alt.stack.is_empty() && tokens(&alt).is_empty());
                }
            }
            let id = if kind == "wanted" {
                src
            } else {
                g.battlefield[3]
            };
            cast(&mut g, A, Some(id));
            resolve(&mut g);
            if kind == "wanted" && !matches!(g.pending(), Decision::Priority { .. }) {
                next(&mut g);
            }
            if matches!(kind, "mahadi" | "descend") {
                until(&mut g, |g| !g.stack.is_empty());
            }
        }
        "tax" => {
            until(&mut g, |g| g.active == B && g.step == Step::Main1);
            cast(&mut g, B, None);
            resolve(&mut g);
            assert!(g.stack.is_empty());
            cast(&mut g, B, None);
            assert_eq!(g.stack.len(), 2);
        }
        "tithe" | "blight" | "innkeeper" => {
            until(&mut g, |s| !s.stack.is_empty());
            assert_eq!(g.active, if kind == "tithe" { B } else { A });
        }
        "artisan" | "draw_two" => {
            for i in 0..=usize::from(kind == "draw_two") {
                cast(&mut g, A, if kind == "artisan" { Some(src) } else { None });
                resolve(&mut g);
                if kind == "draw_two" && i == 0 {
                    assert!(g.stack.is_empty());
                }
            }
        }
        "halfling" | "bandit" | "duodrone" | "combat" => {
            until(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            g.submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(src, Target::Player(B))],
                },
            )
            .unwrap();
            if kind == "combat" {
                assert!(g.stack.is_empty());
                until(&mut g, |s| !s.stack.is_empty());
                assert!(g.player(B).life < 20);
            }
        }
        "tap" | "dredger" | "oven" | "trader" | "vault" | "grave" => {}
        _ => panic!("{}", kind),
    }
    if !c.cost.is_empty() {
        if matches!(kind, "vault" | "trader" | "oven") {
            let empty = build(db, &field[..3], &other, &[]);
            assert!(activate(&empty, empty.battlefield[0]).is_none());
        }
        if matches!(kind, "dredger" | "grave" | "tap") && c.cost.starts_with(['1', '2']) {
            let short = build(
                db,
                &field[..field.len() - if c.cost.starts_with('1') { 2 } else { 1 }],
                &other,
                &grave,
            );
            assert!(activate(
                &short,
                if kind == "grave" {
                    short.player(A).graveyard[0]
                } else {
                    short.battlefield[0]
                }
            )
            .is_none());
        }
        let a = activate(&g, src).expect(p.name);
        g.submit(A, a).unwrap();
        for _ in 0..4 {
            if matches!(g.pending(), Decision::Priority { .. }) {
                break;
            }
            next(&mut g);
        }
        assert_eq!(
            g.player(A).life,
            if matches!(kind, "dredger" | "trader") {
                19
            } else {
                20
            }
        );
        if c.cost.split_whitespace().any(|k| k == "T") {
            assert!(g.obj(src).tapped);
        }
        if matches!(kind, "grave" | "vault") {
            assert!(g.player(A).graveyard.is_empty());
            assert_eq!(g.player(A).exile.len(), 1);
        }
    }
    assert_eq!(g.stack.last().expect(p.name).controller, A);
    assert!(tokens(&g).is_empty());
    resolve(&mut g);
    if matches!(kind, "bandit" | "tithe" | "blight") {
        let payer = if kind == "tithe" { B } else { A };
        let mut decline = g.clone();
        decline
            .submit(
                payer,
                Action::PickOptions {
                    picks: vec![usize::from(kind != "tithe")],
                },
            )
            .unwrap();
        assert!(tokens(&decline).is_empty() && decline.player(A).life == 20);
        if kind == "tithe" {
            assert!(decline
                .battlefield
                .iter()
                .filter(|&&x| decline.obj(x).controller == B)
                .all(|&x| decline.obj(x).tapped));
        }
        g.submit(
            payer,
            Action::PickOptions {
                picks: vec![usize::from(kind == "tithe")],
            },
        )
        .unwrap();
        if kind == "bandit" {
            assert_eq!(g.player(A).life, 19);
        }
        if kind == "blight" {
            if matches!(g.pending(), Decision::PickCards { .. }) {
                g.submit(A, Action::PickCards { cards: vec![src] }).unwrap();
            }
            assert_eq!(g.card_view(src).toughness, Some(1));
        }
    }
    validate(&mut g, p, expected);
    if matches!(kind, "artisan" | "draw_two" | "tax") {
        if kind == "tax" {
            resolve(&mut g);
        }
        cast(
            &mut g,
            if kind == "tax" { B } else { A },
            if kind == "artisan" { Some(src) } else { None },
        );
        resolve(&mut g);
        assert!(g.stack.is_empty());
        assert_eq!(tokens(&g).len(), expected);
    }
    if kind == "innkeeper" {
        until(&mut g, |g| g.active == B && g.step == Step::Main1);
        until(&mut g, |g| g.active == A && g.step == Step::Main1);
        until(&mut g, |g| g.active == B);
        assert_eq!(tokens(&g).len(), 1);
    }
}
